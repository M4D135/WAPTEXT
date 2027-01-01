//! Présentation commune des écrans opérateur.
pub fn escape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for c in raw.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            '\r' | '\n' | '\t' => out.push(c),
            _ if c.is_control() => out.push('\u{fffd}'),
            _ => out.push(c),
        }
    }
    out
}

/// L’objet que porte une ligne ou un repère, tel que la ligne le montre déjà. Le clic droit
/// l’écrit en haut de son menu. Aucune commande ne repart avec un nom ou un chemin lu ici.
pub(crate) fn target(object: &Value) -> String {
    format!(r#" data-object="{}""#, escape(&object.to_string()))
}
/// Objets portés par un rendu, dans l’ordre où il les montre.
#[cfg(test)]
pub(crate) fn targets(html: &str) -> Vec<Value> {
    let marks = [("&quot;", "\""), ("&#39;", "'"), ("&lt;", "<"), ("&gt;", ">"), ("&amp;", "&")];
    html.split(r#" data-object=""#)
        .skip(1)
        .map(|rest| {
            let raw = rest.split('"').next().unwrap().to_owned();
            let raw = marks.iter().fold(raw, |s, (from, to)| s.replace(from, to));
            serde_json::from_str(&raw).unwrap()
        })
        .collect()
}

mod analysis;
pub mod book;
mod coast;
pub mod locations;
mod terrain;
pub(crate) use analysis::date as day;
use serde_json::{json, Value};
type Data = Result<Value, String>;

#[derive(Default)]
pub struct Studio {
    pub(crate) directory: crate::domenia::State,
    work: crate::pesto_work::State,
    analysis: analysis::State,
    pub book: book::Book,
    settings: crate::settings::State,
    pub owner: Option<Value>,
    company: crate::enterprise::State,
    pack: crate::settings::pack::State,
    places: locations::State,
    map: terrain::State,
    last_export: Option<(String, std::path::PathBuf)>,
}

pub(crate) const STALE: &str = "Le relevé WAPT a changé. Rouvrez l’écran et vérifiez la sélection.";
fn selection(v: &Value, count: usize) -> Result<Vec<usize>, String> {
    let list = v.as_array().filter(|a| a.len() <= count).ok_or(STALE)?;
    let mut used = std::collections::HashSet::with_capacity(list.len());
    list.iter()
        .map(|n| {
            n.as_u64()
                .and_then(|i| usize::try_from(i).ok())
                .filter(|&i| i < count && used.insert(i))
                .ok_or_else(|| STALE.to_owned())
        })
        .collect()
}

impl Studio {
    pub(crate) fn recovery_request(&self, v: &Value, revision: u64, count: usize) -> Data {
        if v["module"] != "Annuaire" || v["revision"].as_u64() != Some(revision) {
            return Err(STALE.into());
        }
        selection(&v["selected"], count)?;
        self.directory.recovery_request(&v["form"])
    }

    /// Déconnexion demandée par l’opérateur. Le suivi est vidé lui aussi.
    pub fn forget(&mut self) {
        *self = Self::default()
    }
    /// Aperçus prêts à confirmer. Rend les écrans dont l’affichage est dépassé.
    /// Le plan de noms et l’archive à exporter restent, ils n’écrivent rien.
    pub fn cancel_plans(&mut self) -> Vec<&'static str> {
        [
            ("Annuaire", self.directory.cancel_plans()),
            ("Reglages", self.settings.cancel()),
            ("Entreprise", self.company.cancel()),
            ("Lieux", self.places.cancel()),
        ]
        .into_iter()
        .filter_map(|(name, dropped)| dropped.then_some(name))
        .collect()
    }
    /// Changement de compte, nouvelle connexion ou session perdue. Le suivi ne
    /// contient ni poste ni compte. Il garde les résultats à revoir.
    /// Aperçus que `change_context` abandonne, par type.
    pub(crate) fn waiting(&self) -> Vec<&'static str> {
        let mut out = self.directory.waiting();
        for (on, name) in [
            (self.settings.waiting(), "Import de réglages"),
            (self.pack.waiting(), "Import de configuration"),
            (self.company.waiting(), "Profil de l’entreprise"),
            (self.places.waiting(), "Modification des sites"),
        ] {
            if on {
                out.push(name);
            }
        }
        out
    }
    pub fn change_context(&mut self) {
        let book = std::mem::take(&mut self.book);
        *self = Self { book, ..Self::default() }
    }
    /// Confier l’état de l’annuaire à une lecture en tâche de fond. Comme pour
    /// toute demande d’écran, l’export précédent n’est plus proposé.
    pub(crate) fn preter(&mut self) -> crate::domenia::State {
        self.last_export = None;
        std::mem::take(&mut self.directory)
    }
    pub fn run(
        &mut self,
        v: &Value,
        hosts: &[Value],
        revision: u64,
        query: &mut dyn FnMut(&Value) -> Data,
    ) -> Data {
        if v["revision"].as_u64() != Some(revision) {
            return Err(STALE.into());
        }
        let input = &v["form"];
        let args = input.as_object().ok_or("Formulaire invalide.")?;
        // Les nombres du relevé précédent accompagnent la carte. `Base::read` les borne.
        let previous = |k: &str, f: &Value| k == "base" && v["module"] == "Terrain" && f.is_object();
        if args.len() > 64
            || args.iter().any(|(k, f)| {
                k.len() > 48
                    || !k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    || !previous(k, f)
                        && !f
                            .as_str()
                            .is_some_and(|s| s.len() <= 2_097_152 && !s.contains('\0'))
            })
            || !args.contains_key("op")
        {
            return Err("Vérifiez les champs du formulaire.".into());
        }
        let selected = selection(&v["selected"], hosts.len())?;
        let module = crate::string(&v["module"]);
        if input["op"] == "revealExport" {
            if args.len() != 1 {
                return Err("Aucun chemin fourni par la page n’est accepté.".into());
            }
            let (_, path) = self
                .last_export
                .as_ref()
                .filter(|(source, _)| source == module)
                .ok_or("Export indisponible. Relancez l’export.")?;
            #[cfg(windows)]
            {
                crate::native::reveal_export(path)?;
                return Ok(
                    json!({"module":module,"revision":revision,"revealed":true,"message":"Ouverture du dossier demandée."}),
                );
            }
            #[cfg(not(windows))]
            {
                let _ = path;
                return Err("Explorateur Windows indisponible.".into());
            }
        }
        self.last_export = None;
        let mut result = match module {
            "Annuaire" => self.directory.run(input, hosts, &selected, query),
            "Interventions" => self.work.run(input, hosts, &selected),
            "Analyse" => self.analysis.run(input, hosts, &selected),
            "Operations" => self.book.run(input),
            "Reglages" => self.settings.run(input, self.owner.as_ref()),
            "ClientWapt" => crate::profile::client::run(input),
            "Pack" => self.pack.run(input, self.owner.as_ref(), hosts),
            "Entreprise" => self.company.run(input, hosts),
            "Lieux" => self.places.run(input, hosts),
            "Terrain" => self.map.run(input, hosts, &selected),
            _ => Err("Outil inconnu.".into()),
        }?;
        if result.get("savedSites").is_some() {
            self.map = Default::default();
        }
        if module == "Lieux" {
            if let Some(Value::String(content)) =
                result.as_object_mut().and_then(|o| o.remove("export"))
            {
                result["exportReceipt"] =
                    crate::desktop::export_config("sitesJson", content.as_bytes())?;
            }
        }
        if let Some(path) = result["exportReceipt"]["path"].as_str() {
            self.last_export = Some((module.into(), path.into()));
            result["message"] = json!("Export vérifié sur le disque.");
        }
        if let Some(keys) = result.get("focus") {
            selection(keys, hosts.len())?;
        }
        result["revision"] = json!(revision);
        result["module"] = v["module"].clone();
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn request(page: &str) -> Value {
        json!({"action":"Studio","module":page,"form":{"op":"open"},"revision":7,"selected":[0]})
    }
    fn sample() -> Vec<Value> {
        (1..=2844)
            .map(|i| {
                let (code,place) = [("VA","ASTRAL"),("AM","Arche Minérale"),("CE","Cité Étoile"),("NO","Nuage Opale"),("SL","Station Lunaire"),("PA","Pavillon Azur"),("VI","Vallon Iris"),("CH","Colline Hélios"),("CA","Campus Aurore"),("AU","Atelier Uranie"),("IS","Institut Solaire"),("MA","Maison Astrale"),("AR","Agora Rubis")][i%13];
                let name = format!("P990001{code}0{:02}{:03}", i / 1000 + 1, i % 1000);
                json!({"uuid":format!("00000000-0000-4000-8000-{i:012}"),"name":name,
                "fqdn":name,"site":"Default-First-Site-Name","ou":format!("OU={place}-{code},OU=SITES,OU=WINDOWS 11,OU=Postes,DC=example,DC=invalid"),
                "model":if i%3==0{"Portable 14"}else{"Station 15"},
                "contact":"2026-12-28T07:15:12","os":"Windows 11 Pro","reachable":i%3!=0,
                "version":if i%14==0{"2.6.0"}else{"2.6.1"},"status":if i%8==0{"ERROR"}else{"OK"},
                "audit":if i%12==0{"ERROR"}else{"OK"}})
            })
            .collect()
    }
    #[test]
    fn fenetre_fermee_et_aucune_requete_implicite() {
        let mut studio = Studio::default();
        for module in ["Annuaire", "Interventions", "Analyse", "Operations"] {
            let hosts = vec![json!({"name":"<script>test</script>","uuid":"abc"})];
            let mut req = request(module);
            let mut never = |_: &Value| -> Data { panic!("appel réseau à l’ouverture") };
            let data = studio.run(&req, &hosts, 7, &mut never).unwrap();
            assert!(data["html"]
                .as_str()
                .is_some_and(|s| s.contains("button") && !s.contains("<script>")));
            for selected in [json!([1]), json!([0, 0]), json!([-1]), json!(["0"])] {
                req["selected"] = selected;
                assert!(studio.run(&req, &hosts, 7, &mut never).is_err());
            }
            req["selected"] = json!([0]);
            assert!(studio.run(&req, &hosts, 8, &mut never).is_err());
            req["form"] = json!({"op":"open","req":{"action":"Move"}});
            assert!(studio.run(&req, &hosts, 7, &mut never).is_err());
        }
        assert!(matches!(
            crate::route(r#"{"action":"DirectoryBrowse","op":"tree"}"#),
            crate::Route::Local(_)
        ));
    }

    #[test]
    fn la_carte_recoit_le_releve_precedent() {
        let hosts = vec![json!({"name":"PC-1","businessSite":"AA","status":"ERROR"})];
        let base = json!({"stamp":"30/12/2026 18:24:00","total":1,"sites":[["AA",1,0,0,0]]});
        let mut never = |_: &Value| -> Data { panic!("aucune lecture") };
        for (page, ok) in [("Terrain", true), ("Analyse", false)] {
            let mut req = request(page);
            req["form"]["base"] = base.clone();
            let got = Studio::default().run(&req, &hosts, 7, &mut never);
            assert_eq!(got.is_ok(), ok, "{page}");
            assert!(!ok || crate::string(&got.unwrap()["html"]).contains("Erreur WAPT +1"));
        }
        let mut req = request("Terrain");
        req["form"]["base"] = json!([1]);
        assert!(Studio::default().run(&req, &hosts, 7, &mut never).is_err());
    }

    // Parc artificiel commun aux captures et aux tests DOM. Aucune identité de production.
    #[test]
    fn ecrans_synthetiques() {
        let mut studio = Studio::default();
        let mut hosts = sample();
        for row in &mut hosts {
            crate::sites::annotate(row)
        }
        locations::enrich(&mut hosts);
        // Un lieu qui garde des postes ne se supprime pas : l’aperçu porte sur le premier lieu vide.
        let list = locations::State::default().run(&json!({"op":"open"}), &hosts).unwrap();
        let vide = crate::string(&list["html"]).split("<tr ").skip(1).position(|r| r.contains("&quot;held&quot;:0") || r.contains(r#""held":0"#)).unwrap().to_string();
        let service = hosts.iter().find(|h| h["businessSite"] == "VA" && crate::string(&h["serviceCode"]).len() == 3).unwrap();
        let service = format!("VA/{}", crate::string(&service["serviceCode"]));
        let mut outputs = json!({});
        for (page, form) in [
            ("Terrain", json!({"op":"open"})),
            ("Terrain", json!({"op":"layer","key":"volume"})),
            ("Terrain", json!({"op":"layer","key":"attention"})),
            ("Terrain", json!({"op":"layer","key":"status"})),
            ("Terrain", json!({"op":"site","key":"VA"})),
            ("Terrain", json!({"op":"zoom","key":"VA"})),
            ("Terrain", json!({"op":"pan","key":"96,0"})),
            ("Terrain", json!({"op":"back","key":""})),
            ("Terrain", json!({"op":"zoom","key":"VA"})),
            ("Terrain", json!({"op":"out","key":""})),
            ("Terrain", json!({"op":"wide","key":""})),
            ("Terrain", json!({"op":"focus","key":"VA"})),
            ("Terrain", json!({"op":"focusFlags","key":"VA"})),
            ("Terrain", json!({"op":"lots","key":"VA"})),
            ("Terrain", json!({"op":"sheet","key":"VA"})),
            ("Lieux", json!({"op":"open"})),
            ("Lieux", json!({"op":"copyPlace","key":"0"})),
            ("Terrain", json!({"op":"lotsFlags","key":"VA"})),
            ("Terrain", json!({"op":"focusCause","key":"VA"})),
            ("Terrain", json!({"op":"focusService","key":service})),
            ("Terrain", json!({"op":"step","key":"next"})),
            ("Terrain", json!({"op":"batch","key":"signals"})),
            ("Terrain", json!({"op":"batchGo","key":""})),
            ("Lieux", json!({"op":"deletePlace","key":vide})),
            ("Lieux", json!({"op":"editPlace","key":"0","label":"Astral","town":"Ville","code":"VA","lat":"44.2","lon":"4.6","aliases":"","linkedCodes":""})),
            ("Lieux", json!({"op":"mergePlaces","key":"0","other":"1"})),
            ("Lieux", json!({"op":"dropPlaces","name":"essai.csv","data":"Tm9tO0NvZGUKVW47QUEKRGV1eDtBQQo="})),
            ("Lieux", json!({"op":"mapPlaces","label":"0","code":"1"})),
            ("Lieux", json!({"op":"cancelPlaces"})),
            ("Entreprise", json!({"op":"open"})),
            ("ClientWapt", json!({"op":"open"})),
            ("Pack", json!({"op":"open"})),
            ("Pack", json!({"op":"exportPortable","sites":"1","display":"1","rules":"1"})),
            ("Pack", json!({"op":"loadMap"})),
            ("Pack", json!({"op":"loadRules"})),
            (
                "Pack",
                json!({"preprodTarget":"XY","op":"preview","display":"1","filters":"1","rules":"1","sites":"1"}),
            ),
            ("Reglages", json!({"op":"open"})),
            ("Annuaire", json!({"op":"open"})),
            ("Analyse", json!({"op":"open"})),
            ("Analyse", json!({"op":"field","key":"businessSite"})),
            ("Analyse", json!({"op":"findValue","needle":"VA"})),
            ("Operations", json!({"op":"open"})),
            ("Interventions", json!({"op":"open"})),
            (
                "Interventions",
                json!({"op":"preview","source":"paste","names":"P990001NO001003\nP990001CE001002\nP990001CE001002\nP990001YY170001","mode":"rename","kind":"P","site":"AA","service":"808","start":"001","renumber":"1"}),
            ),
            ("Interventions", json!({"op":"setup"})),
            (
                "Interventions",
                json!({"op":"preview","source":"selection","mode":"rename","kind":"P","site":"AA","service":"808","start":"001","renumber":"1"}),
            ),
            ("Interventions", json!({"op":"appendPreview"})),
        ] {
            let mut req = request(page);
            req["selected"] = json!([0, 1, 2]);
            req["form"] = form.clone();
            let rendered = studio
                .run(&req, &hosts, 7, &mut |_| panic!("accès extérieur"))
                .unwrap();
            let mut key = format!("{}-{}", page, crate::string(&form["op"]));
            if form["op"] == "layer" {
                key.push('-');
                key.push_str(crate::string(&form["key"]));
            }
            if form["source"] == "selection" {
                key.push_str("-selection");
            }
            outputs[key] = rendered;
        }
        studio.book.journal.sample();
        for (name, op) in [("journal", "open"), ("effacer", "journalErase")] {
            let mut req = request("Operations");
            req["form"] = json!({"op":op});
            let view = studio.run(&req, &hosts, 7, &mut |_| panic!("accès extérieur")).unwrap();
            outputs[format!("Operations-{name}")] = view;
        }
        let mut empty = terrain::State::default()
            .update(
                &json!({"op":"open"}),
                &hosts,
                &[0, 1, 2],
                &Default::default(),
                "",
            )
            .unwrap();
        empty["revision"] = json!(7);
        empty["module"] = json!("Terrain");
        outputs["Terrain-empty"] = empty;
        if let Some(path) = std::env::var_os("WX_FIXTURES") {
            std::fs::write(path, outputs.to_string()).unwrap()
        }
    }
}
