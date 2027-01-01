//! Projection des colonnes de localisation et fusion des sources locales.
use super::*;

const MASTER: &str =
    "Fichier maître refusé. Il est tronqué, modifié à la main ou créé par une version plus récente.";
const NO_SITES: &str = "Ce fichier maître ne contient aucun lieu.";

// Nommer la fiche en cause évite de chercher dans tout le fichier.
fn conflict(item: &Value) -> String {
    format!(
        "Un code et un libellé désignent des lieux différents pour « {} ». Corrigez le conflit avant la fusion.",
        string(&item["label"])
    )
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Input {
    Native,
    Directory,
    Geographic,
}

// Le choix d’un fichier n’exige pas que le second soit déjà chargé.
// Conserver la projection et ses règles, jamais le document d’origine.
#[derive(Clone)]
pub(crate) struct Source {
    pub(crate) data: Value,
    kind: Input,
    pub(crate) catalog: pesto::Catalog,
}

impl Source {
    pub(crate) fn waiting(&self) -> bool {
        self.catalog.has_rules() && self.data["places"].as_array().is_some_and(Vec::is_empty)
    }
    /// Lieux à compléter avec les codes de l’autre fichier. Face à un fichier
    /// de codes, un export ou un fichier maître les apporte comme un CSV.
    pub(crate) fn labels(&self, other: Option<&Self>) -> BTreeSet<String> {
        let coded = other.is_some_and(|source| source.kind == Input::Directory);
        if self.kind != Input::Geographic && !(coded && self.kind == Input::Native) {
            return BTreeSet::new();
        }
        let places = self.data["places"].as_array().into_iter().flatten();
        places
            .filter(|p| !is_preprod(p))
            .map(|p| string(&p["label"]).to_owned())
            .collect()
    }
    pub(crate) fn pair(&self, other: &Self) -> Data {
        let geographic = |source: &Self| {
            source.kind == Input::Geographic
                || source.data["places"].as_array().is_some_and(|rows| {
                    rows.iter()
                        .any(|r| coords(r).is_some() || !string(&r["town"]).is_empty())
                })
        };
        let coded = self.kind == Input::Directory && !other.labels(Some(self)).is_empty();
        let (first, second) = if coded || (!geographic(self) && geographic(other)) {
            (other, self)
        } else {
            (self, other)
        };
        let places = first.labels(Some(second));
        if (first.waiting() || second.waiting()) && places.is_empty() {
            return Err(NEED_PLACES.into());
        }
        let mut incoming = second.data.clone();
        if !places.is_empty() {
            second.catalog.align_declared(
                incoming["places"].as_array_mut().ok_or(INVALID)?,
                first.data["places"]
                    .as_array()
                    .ok_or(INVALID)?
                    .iter()
                    .flat_map(tokens),
            )?;
        }
        let mut next = merge(&first.data, &incoming, second.kind, "complete")?;
        if !places.is_empty() {
            pesto::Catalog::apply(
                &[(1, &second.catalog)],
                next["places"].as_array_mut().ok_or(INVALID)?,
                &places,
            )?;
        }
        check(&next)?;
        Ok(next)
    }
}

fn labels(data: &Value) -> BTreeSet<String> {
    data["places"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| string(&r["label"]).to_owned())
        .collect()
}

pub(crate) fn project(raw: &str) -> Result<Source, String> {
    let mut catalog = pesto::Catalog::default();
    let text = raw.trim().trim_start_matches('\u{feff}').trim_start();
    let (data, kind) = if !text.starts_with('{') {
        (glpi::csv(text)?, Input::Geographic)
    } else {
        let value: Value = serde_json::from_str(text).map_err(|_| INVALID)?;
        if !crate::master::unique_keys(text) {
            return Err(INVALID.into());
        }
        if value["kind"] == "pesto.references" {
            (pesto::references(&value, &mut catalog)?, Input::Directory)
        } else if pesto::recognizes(&value) {
            (pesto::directory(&value, &mut catalog)?, Input::Directory)
        } else if glpi::recognizes(&value) {
            (glpi::parse(&value)?, Input::Geographic)
        } else if string(&value["format"]).starts_with("WAPTEXT-Master-") {
            // Un fichier maître valide fournit ses lieux. Ses réglages restent à leur place.
            let master = crate::master::checked(text).ok_or(MASTER)?;
            let sites = master.get("sites").filter(|v| v.is_object());
            (sites.ok_or(NO_SITES)?.clone(), Input::Native)
        } else {
            (value, Input::Native)
        }
    };
    check(&data)?;
    unambiguous(&data)?;
    if data["places"].as_array().is_some_and(Vec::is_empty)
        && !catalog.has_rules()
        && kind != Input::Native
    {
        return Err(INVALID.into());
    }
    Ok(Source {
        data,
        kind,
        catalog,
    })
}

pub(super) fn combine(before: &Value, texts: &[&str], mode: &str) -> Data {
    combine_with(before, texts, mode, &[], |_| {})
}

pub(super) fn combine_with(
    before: &Value,
    texts: &[&str],
    mode: &str,
    hosts: &[Value],
    read: impl FnMut(&mut Catalog),
) -> Data {
    let mut sources = texts
        .iter()
        .map(|raw| project(raw))
        .collect::<Result<Vec<_>, _>>()?;
    let (mut next, offer) = assemble(before, &mut sources, mode, read)?;
    if offer {
        join_preprod(before, &mut next, hosts)?;
    }
    Ok(next)
}

/// Réunit une ou deux sources à la liste en place. Le second résultat indique
/// si la préproduction peut rejoindre le siège. Lors d’un import séparé, les
/// lieux déjà chargés peuvent tenir lieu de CSV.
pub(super) fn assemble(
    before: &Value,
    sources: &mut [Source],
    mode: &str,
    mut read: impl FnMut(&mut Catalog),
) -> Result<(Value, bool), String> {
    check(before)?;
    if !matches!(mode, "complete" | "keep" | "replace" | "all") {
        return Err("Choix de fusion invalide.".into());
    }
    let complete = mode == "complete";
    let (next, kind, both) = match sources {
        [item] => {
            if complete && item.catalog.has_roots() && !labels(before).is_empty() {
                read(&mut item.catalog);
                item.catalog.align_declared(
                    item.data["places"].as_array_mut().ok_or(INVALID)?,
                    before["places"]
                        .as_array()
                        .ok_or(INVALID)?
                        .iter()
                        .flat_map(tokens),
                )?;
            }
            let mut next = merge(before, &item.data, item.kind, mode)?;
            if complete && item.catalog.has_rules() {
                pesto::Catalog::apply(
                    &[(1, &item.catalog)],
                    next["places"].as_array_mut().ok_or(INVALID)?,
                    &labels(before),
                )?;
                check(&next)?;
            }
            if item.catalog.has_rules() && next["places"].as_array().is_some_and(Vec::is_empty) {
                return Err(NEED_PLACES.into());
            }
            (next, item.kind, false)
        }
        [first, second] => {
            let both = [(&*first, &*second), (&*second, &*first)]
                .into_iter()
                .any(|(codes, places)| {
                    codes.kind == Input::Directory && !places.labels(Some(codes)).is_empty()
                });
            // Une préproduction libre dans un export est un retrait ou un choix
            // laissé au bandeau. Ne pas la rattacher sans demande.
            let free = [&*first, &*second].into_iter().any(|source| {
                source.kind == Input::Native && unassigned_preprod(&source.data).is_some()
            });
            if both && complete {
                let codes = if first.kind == Input::Directory {
                    &mut first.catalog
                } else {
                    &mut second.catalog
                };
                if codes.has_roots() {
                    read(codes);
                }
            }
            (
                merge(before, &first.pair(second)?, Input::Native, mode)?,
                Input::Native,
                both && !free,
            )
        }
        _ => return Err("Choisissez une ou deux sources de sites.".into()),
    };
    // Dans Sites et lieux, les deux fichiers peuvent être validés en deux
    // étapes. Ne pas recalculer une règle à la relecture du format portable.
    let offer = both
        || (kind != Input::Native
            && complete
            && !before["places"].as_array().unwrap().is_empty());
    Ok((next, offer))
}

#[cfg(test)]
fn prepare(before: &Value, raw: &str, mode: &str) -> Data {
    combine(before, &[raw], mode)
}

pub(super) fn tokens(v: &Value) -> impl Iterator<Item = &str> {
    std::iter::once(string(&v["label"]))
        .chain(v["aliases"].as_array().into_iter().flatten().map(string))
}
pub(super) const RULES: [&str; 5] = [
    "siteType",
    "preprod",
    "preprodService",
    "services",
    "linkedCodes",
];

pub(super) fn complete(current: &mut Value, incoming: &Value) -> Result<(), String> {
    let before = string(&current["code"]);
    let after = string(&incoming["code"]);
    if valid_code(before) && valid_code(after) && before != after {
        return Err(conflict(incoming));
    }
    if before.is_empty() && !after.is_empty() {
        current["code"] = incoming["code"].clone()
    }
    if string(&current["town"]).is_empty() {
        current["town"] = incoming["town"].clone()
    }
    if coords(current).is_none() && coords(incoming).is_some() {
        for key in ["lat", "lon"] {
            current[key] = incoming[key].clone()
        }
    }
    let mut existing = tokens(current).map(normalize).collect::<BTreeSet<_>>();
    let aliases = current["aliases"].as_array_mut().ok_or(INVALID)?;
    for token in tokens(incoming) {
        if existing.insert(normalize(token)) {
            aliases.push(json!(token));
        }
    }
    for key in RULES {
        let Some(value) = incoming.get(key) else {
            continue;
        };
        if current.get(key).is_none() {
            current[key] = value.clone();
        } else if matches!(key, "services" | "linkedCodes") {
            let codes = current[key].as_array_mut().ok_or(INVALID)?;
            for item in value.as_array().ok_or(INVALID)? {
                if !codes.contains(item) {
                    codes.push(item.clone());
                }
            }
        } else if current[key] != *value {
            return Err("Deux règles de préproduction se contredisent pour un site.".into());
        }
    }
    Ok(())
}

fn merge(before: &Value, incoming: &Value, kind: Input, mode: &str) -> Data {
    let old = before["places"].as_array().ok_or(INVALID)?;
    let mut rows = if mode == "all" {
        Vec::new()
    } else {
        old.clone()
    };
    let mut ids: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    for (i, p) in old.iter().enumerate() {
        for token in tokens(p) {
            ids.entry(normalize(token))
                .or_default()
                .insert(i);
        }
    }
    let mut seen = BTreeSet::new();
    for mut item in incoming["places"]
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .cloned()
    {
        let mut matched = BTreeSet::new();
        for token in tokens(&item) {
            if let Some(matches) = ids.get(&normalize(token)) {
                matched.extend(matches.iter().copied());
            }
        }
        let code = string(&item["code"]);
        if let Some(i) = old
            .iter()
            .position(|p| valid_code(code) && p["code"] == code)
        {
            matched.insert(i);
        }
        if matched.len() > 1 {
            return Err(conflict(&item));
        }
        let Some(i) = matched.first().copied() else {
            rows.push(item);
            continue;
        };
        if !seen.insert(i) {
            return Err(conflict(&item));
        }
        if kind == Input::Directory {
            for k in ["town", "lat", "lon"] {
                item[k] = old[i][k].clone()
            }
        }
        if kind == Input::Geographic {
            for k in RULES.into_iter().chain(["code"]) {
                if let Some(previous) = old[i].get(k) {
                    item[k] = previous.clone()
                }
            }
        }
        match mode {
            "all" => rows.push(item),
            "keep" => (),
            "replace" => rows[i] = item,
            _ => complete(&mut rows[i], &item)?,
        }
    }
    let next = json!({"format":FMT,"places":rows});
    check(&next)?;
    unambiguous(&next)?;
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    const TABLE:&str="\u{feff}Type;Id;VilleId;Nom;Alias;Latitude;Longitude;Contact;Adresse\r\nSite;a;b;\"Île; Ouest\";Ouest | Îlot;43,123;5.25;\"personnel\nprivé\";Rue\r\nVille;b;;Test;;;;;\r\n";
    #[test]
    fn projection_et_fusions_stables() {
        let empty = json!({"format":FMT,"places":[]});
        let mut base = prepare(&empty, TABLE, "complete").unwrap();
        assert_eq!(base["places"][0]["town"], "Test");
        assert_eq!(base["places"][0]["lat"], 43.123);
        assert!(!base.to_string().contains("personnel") && !base.to_string().contains("Rue"));
        base["places"][0]["code"] = json!("AB");
        base["places"][0]["lat"] = json!(45);
        base["places"][0]["aliases"] = json!(["Ancien"]);
        for mode in ["complete", "keep", "replace", "all"] {
            let result = prepare(&base, TABLE, mode).unwrap();
            assert_eq!(result, prepare(&result, TABLE, mode).unwrap());
            assert_eq!(result["places"][0]["code"], "AB");
            assert_eq!(
                result["places"][0]["aliases"].as_array().unwrap().len(),
                match mode {
                    "complete" => 3,
                    "keep" => 1,
                    _ => 2,
                }
            );
            assert_eq!(result, prepare(&result, &result.to_string(), mode).unwrap());
        }
    }
    #[test]
    fn coordonnees_facultatives_et_import_reel_optionnel() {
        let base = json!({"format":FMT,"places":[{"label":"Île; Ouest","town":"","aliases":[],"lat":null,"lon":null,"code":"ZZ"}]});
        check(&base).unwrap();
        let m = prepare(&base, TABLE, "complete").unwrap();
        assert_eq!(m["places"][0]["code"], "ZZ");
        assert_eq!(m["places"][0]["town"], "Test");
        assert_eq!(m["places"][0]["lat"], 43.123);
        if let Some(path) = std::env::var_os("WX_TEST_GLPI_26") {
            let raw = std::fs::read_to_string(path).unwrap();
            let mapped = prepare(&json!({"format":FMT,"places":[]}), &raw, "complete").unwrap();
            assert_eq!(mapped["places"].as_array().unwrap().len(), 26);
            assert_eq!(prepare(&mapped, &raw, "complete").unwrap(), mapped);
        }
    }
    #[test]
    fn lieux_incomplets_sans_coordonnees_et_ambiguite() {
        let empty = json!({"format":FMT,"places":[]});
        let missing = TABLE.replace("43,123;5.25", ";");
        let cfg = prepare(&empty, &missing, "complete").unwrap();
        assert!(cfg["places"][0]["lat"].is_null());
        assert_eq!(cfg, prepare(&cfg, &missing, "complete").unwrap());
        for raw in [
            TABLE.replace("43,123", ""),
            TABLE.replace("43,123;5.25", "NaN;NaN"),
            format!("{TABLE}Site;zz;b;Autre;Ouest;46;1;;\n"),
            cfg.to_string()
                .replace(r#""town":"#, r#""to\u0077n":"X","town":"#),
        ] {
            assert!(prepare(&empty, &raw, "complete").is_err());
        }
    }

    #[test]
    fn rejets() {
        let empty = json!({"format":FMT,"places":[]});
        for bad in [
            TABLE.replace(";a;b;", ";a;c;"),
            TABLE.replace("43,123", "94"),
            TABLE.replace("\"Île", "Île"),
        ] {
            assert!(prepare(&empty, &bad, "all").is_err())
        }
        let mut base = prepare(&empty, TABLE, "all").unwrap();
        base["places"][0]["code"] = json!("A");
        let mut other = base.clone();
        let mut second = base["places"][0].clone();
        second["label"] = json!("Deux");
        second["code"] = json!("B");
        base["places"].as_array_mut().unwrap().push(second);
        other["places"][0]["code"] = json!("B");
        assert!(prepare(&base, &other.to_string(), "replace").is_err())
    }
}

#[cfg(test)]
mod import_tests {
    use super::*;
    fn empty() -> Value {
        json!({"format":FMT,"places":[]})
    }
    #[test]
    fn lieux_en_place_lecture_limitee_au_mode_completer() {
        let places = prepare_import(&empty(), &["Site;Alias\nAtelier;Agence"], "complete").unwrap();
        let raw =
            json!({"OUSite":[{"Nom":"Racine","OU":"OU=Groupe,DC=example,DC=invalid"}]}).to_string();
        let result = combine_with(&places, &[&raw], "complete", &[], |catalog| {
            catalog.discover("example.invalid", "", |_, _| {
                Ok(vec![vec!["AgenceMN".into()]])
            })
        })
        .unwrap();
        assert_eq!(result["places"][0]["code"], "MN");
        for mode in ["keep", "all", "replace"] {
            combine_with(&places, &[&raw], mode, &[], |_| {
                panic!("Lecture sans complément")
            })
            .unwrap();
        }
    }

    #[test]
    fn lieux_imports_successifs_et_paire_dans_les_deux_ordres() {
        let map = "Site;Alias\nMarbre;Siège";
        let cfg = json!({"TAGS":[{"Site":"PREPROD","Tag":"ZX"}]}).to_string();
        for [first, second] in [[map, cfg.as_str()], [cfg.as_str(), map]] {
            let one = prepare_import(&empty(), &[first], "complete").unwrap();
            let two = prepare_import(&one, &[second], "complete").unwrap();
            let both = prepare_import(&empty(), &[first, second], "complete").unwrap();
            for pair in [&two, &both] {
                assert_eq!(linked_codes(pair).unwrap()["ZX"], "MA");
                assert_eq!(prepare_import(pair, &[map], "complete").unwrap(), *pair);
            }
        }
    }
    #[test]
    fn reimport_avec_un_accent_ou_un_tiret_different_complete_la_meme_fiche() {
        let one = prepare_import(&empty(), &["Site;Alias\nÎle Nord;Agence"], "complete").unwrap();
        for name in ["Ile Nord", "Île-Nord"] {
            let raw = format!("Site;Alias;Commune\n{name};Quai;Ville");
            let two = prepare_import(&one, &[&raw], "complete").unwrap();
            assert_eq!(two["places"].as_array().unwrap().len(), 1);
            assert_eq!(two["places"][0]["label"], "Île Nord");
            assert_eq!(two["places"][0]["town"], "Ville");
        }
        // Un vrai doublon nomme la fiche au lieu de refuser tout le fichier sans cause.
        let twice = "Site;Alias\nPort Est;Quai\nPort-Est;Digue";
        let error = prepare_import(&empty(), &[twice], "complete").unwrap_err();
        assert!(error.contains("« Port-Est » figure deux fois"), "{error}");
        let mut split = one.clone();
        split["places"][0]["code"] = json!("AB");
        let other = json!({"label":"Port","town":"","aliases":[],"code":"CD"});
        split["places"].as_array_mut().unwrap().push(other);
        let error = prepare_import(&split, &["Site;Alias\nPort;Agence"], "complete").unwrap_err();
        assert!(error.contains("différents pour « Port »"), "{error}");
    }
    #[test]
    fn un_alias_partage_par_deux_lignes_est_nomme_dans_le_refus() {
        let raw = "Site;Alias\nCampus;Annexe\nDépôt;annexe";
        let error = prepare_import(&empty(), &[raw], "complete").unwrap_err();
        assert!(error.contains("« annexe »"), "{error}");
    }
    fn source() -> Value {
        json!({
            "CONF":[{"PreprodSite":"007","Domaine":"exclu","Prefixe":"exclu","Password":"exclu"}],
            "OUBase":[{"Nom":"PREPROD","OU":"OU=Essai,DC=example,DC=invalid"}],
            "OUSite":[{"Nom":"Atelier","OU":"OU=Essai,DC=example,DC=invalid"}],
            "TAGS":[{"Site":"Atelier","Tag":"AB"},{"Site":"*Atelier*","Tag":"XX"}],
            "NameCatalogue":[{"Site":"AB","Service":"010"},{"Site":"AB","Service":"010"},{"Site":"XY","Service":"999"}]
        })
    }

    #[test]
    fn preproduction_reconcilie_deux_projections_dans_les_deux_sens() {
        let csv="Type;Id;VilleId;Nom;Alias;Latitude;Longitude;Contact;Adresse\nSite;a;b;Campus;Essai;47,25;2,1;exclu;exclu\nVille;b;;Commune;;;;;\n";
        let initial = empty();
        let config = source().to_string();
        let a = prepare_import(&initial, &[csv], "complete")
            .unwrap()
            .to_string();
        let b = prepare_import(&initial, &[&config], "complete")
            .unwrap()
            .to_string();
        let expected = prepare_import(&initial, &[&a, &b], "complete").unwrap();
        assert_eq!(
            expected,
            prepare_import(&initial, &[&b, &a], "complete").unwrap()
        );
        assert_eq!(
            expected,
            prepare_import(&initial, &[csv, &config], "complete").unwrap()
        );
        assert_eq!(
            expected,
            prepare_import(&expected, &[&a, &b], "complete").unwrap()
        );
        assert_eq!(
            expected["places"],
            json!([{
                "code":"AB","label":"Campus","town":"Commune","lat":47.25,"lon":2.1,
                "aliases":["Essai","Atelier"],"siteType":"preprod","preprod":true,
                "preprodService":"007","services":["010"]
            }])
        );
        for term in ["exclu", "DC=", "OU=", "999", "XX"] {
            assert!(!expected.to_string().contains(term))
        }
        let mut html = String::new();
        changes(&mut html, &initial, &expected);
        assert!(html.contains("Préproduction") && html.contains("site AB · service 007"));
        let modified=edited(expected.clone(),&json!({"key":"0","label":"Campus","aliases":"Essai | Atelier","town":"Ville","lat":"47,25","lon":"2.1","code":"AB"})).unwrap();
        assert_eq!(modified["places"][0]["services"], json!(["010"]));
        assert_eq!(modified["places"][0]["preprodService"], "007");
        let typed=edited(expected.clone(),&json!({"key":"0","label":"Campus","siteType":"site","services":"a1 | 001","town":"Ville","code":"AB","preprodService":""})).unwrap();
        assert_eq!(typed["places"][0]["preprod"], false);
        assert_eq!(typed["places"][0]["services"], json!(["A1", "001"]));
        assert!(typed["places"][0].get("preprodService").is_none());
    }
    #[test]
    fn pas_de_rattachement_implicite_par_le_service() {
        let raw = json!({"CONF":[{"PreprodSite":"001"}],"OUSite":[{"Nom":"Autre","OU":"OU=Autre,DC=example"}]});
        let cfg = prepare_import(&empty(), &[&raw.to_string()], "complete").unwrap();
        let place = &cfg["places"][1];
        assert_eq!(place["preprodService"], "001");
        assert_eq!(place["code"], "");
        assert!(place["lat"].is_null());
        let resolved = bindings(
            &cfg,
            &[json!({"ouSite":"VA","siteLabelOU":"Préproduction"})],
        );
        assert!(resolved[1].code.is_empty());
    }
    #[test]
    fn sites_explicites_et_services_du_referentiel() {
        let rules = json!({"V2DirectorySites":[{"Name":"Est","Code":"A1","OU":"OU=Test,DC=example","Id":"exclu"}]});
        let tags = json!({"kind":"pesto.references","schema":1,"version":"test","sites":[{"pattern":"Test","code":"a1"}],"services":[{"site":"A1","code":"007","name":"exclu"}]});
        let result = prepare_import(
            &empty(),
            &[&rules.to_string(), &tags.to_string()],
            "complete",
        )
        .unwrap();
        assert_eq!(result["places"].as_array().unwrap().len(), 1);
        assert_eq!(result["places"][0]["services"], json!(["007"]));
        assert!(!result.to_string().contains("exclu"));
    }
    #[test]
    fn refus_atomique_des_cles_dupliquees_et_des_codes_contradictoires() {
        let cfg = source().to_string();
        let dup = r#"{"CONF":[{"PreprodSite":"001","Preprod\u0053ite":"777"}]}"#;
        for raw in [
            dup.to_owned(),
            cfg.replace("007", "007 / X"),
            cfg.replace("AB", "ZZ"),
            cfg.replace("007", "002"),
        ] {
            assert!(prepare_import(&empty(), &[&cfg, &raw], "complete").is_err());
        }
        let base = prepare_import(&empty(), &[&cfg], "complete").unwrap();
        for (k, v) in [
            ("preprod", json!(false)),
            ("siteType", json!("inconnu")),
            ("services", json!(["001", "001"])),
            ("services", json!(["bad/path"])),
            ("preprodService", json!("0077XYZ")),
        ] {
            let mut candidate = base.clone();
            candidate["places"][0][k] = v;
            assert!(check(&candidate).is_err());
        }
    }

    #[test]
    fn csv_and_site_links_can_be_completed_in_either_order() {
        let csv = "Type;Id;VilleId;Nom;Alias;Latitude;Longitude\nSite;a;;Campus;Essai;47.25;2.1";
        let source = json!({"format":FMT,"places":[
            {"label":"Antenne","town":"","aliases":["Essai"],"code":"AA","linkedCodes":["BB","CC"]}
        ]})
        .to_string();
        let pair = prepare_import(&empty(), &[csv, &source], "complete").unwrap();
        assert_eq!(
            prepare_import(&empty(), &[&source, csv], "complete").unwrap(),
            pair
        );
        for [first, second] in [[csv, source.as_str()], [source.as_str(), csv]] {
            let current = prepare_import(&empty(), &[first], "complete").unwrap();
            let result = prepare_import(&current, &[second], "complete").unwrap();
            assert_eq!(result["places"].as_array().unwrap().len(), 1);
            let row = &result["places"][0];
            assert_eq!(row["linkedCodes"], json!(["BB", "CC"]));
            assert_eq!(row["code"], "AA");
            assert_eq!(coords(row), Some((47.25, 2.1)));
        }
        let mut preview = String::new();
        changes(&mut preview, &empty(), &pair);
        assert!(preview.contains("Rattachements modifiés (2)"));
        assert!(preview.contains("BB</th><td>–</td><td>AA</td>"));
        let mut no_links = pair.clone();
        no_links["places"][0]
            .as_object_mut()
            .unwrap()
            .remove("linkedCodes");
        assert_eq!(
            prepare_import(&pair, &[&no_links.to_string()], "complete").unwrap(),
            pair
        );
    }

    #[test]
    fn complete_linked_codes_retains_label_coordinates_and_rules() {
        let before = json!({"format":FMT,"places":[
            {"code":"AA","label":"Alpha","aliases":[],"town":"Ville","lat":47.1,"lon":3.5,"linkedCodes":["BB"]},
            {"code":"BB","label":"Beta","aliases":[],"town":""}
        ]});
        let incoming=json!({"format":FMT,"places":[
            {"code":"AA","label":"Annexe","aliases":[],"town":"","lat":48.2,"lon":3.4,"linkedCodes":["BB","CC"]}
        ]}).to_string();
        let merged = prepare_import(&before, &[&incoming], "complete").unwrap();
        let first = &merged["places"][0];
        assert_eq!(first["label"], "Alpha");
        assert_eq!(first["aliases"], json!(["Annexe"]));
        assert_eq!(first["linkedCodes"], json!(["BB", "CC"]));
        assert_eq!(coords(first), Some((47.1, 3.5)));
        assert_eq!(merged["places"][1], before["places"][1]);
        assert_eq!(
            merged,
            prepare_import(&merged, &[&incoming], "complete").unwrap()
        );
        assert_eq!(
            merged,
            prepare_import(&empty(), &[&merged.to_string()], "complete").unwrap()
        );
        let conflict = json!({"format":FMT,"places":[
            {"code":"CC","label":"Gamma","town":"","aliases":[],"linkedCodes":["BB"]}
        ]})
        .to_string();
        assert!(prepare_import(&before, &[&conflict], "complete").is_err());
    }
}
