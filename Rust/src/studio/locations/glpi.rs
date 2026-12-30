//! Les deux applications ne conservent que les lieux. Les identifiants
//! servent uniquement à résoudre la commune d’un site dans le fichier source.
use super::{normalize, Data, FMT};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const BAD: &str =
    "Fichier de lieux invalide. Vérifiez les communes, les sites, les alias et les coordonnées.";
const LIST: &str = "~glpi-list-v1:";
const TEXT: &str = "~glpi-text-v1:";

pub(super) const TWICE: &str =
    "figure deux fois, aux accents et à la ponctuation près. Gardez une seule fiche.";
pub(super) fn twice(label: &str) -> String {
    format!("Le lieu « {label} » {TWICE}")
}

fn cell(raw: &str) -> Result<String, &'static str> {
    match raw.strip_prefix(TEXT) {
        Some(encoded) => String::from_utf8(STANDARD.decode(encoded).map_err(|_| BAD)?)
            .map(|s| s.trim().to_owned())
            .map_err(|_| BAD),
        None => Ok(raw.to_owned()),
    }
}

fn aliases(raw: &str, simple: bool) -> Result<Vec<String>, &'static str> {
    if let Some(encoded) = raw.strip_prefix(LIST) {
        // Une entrée encodée peut elle-même contenir un séparateur.
        let bytes = STANDARD.decode(encoded).map_err(|_| BAD)?;
        return serde_json::from_slice(&bytes).map_err(|_| BAD);
    }
    let separators: &[char] = if simple {
        &[';', '|', '\r', '\n']
    } else {
        &['|']
    };
    Ok(cell(raw)?
        .split(separators)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect())
}

fn number(raw: &str) -> Result<Option<f64>, &'static str> {
    let value = cell(raw)?;
    if value.is_empty() {
        return Ok(None);
    }
    // Les exports destinés au tableur protègent aussi les nombres négatifs.
    let x = value
        .strip_prefix('\'')
        .unwrap_or(&value)
        .replace(',', ".")
        .parse::<f64>()
        .map_err(|_| BAD)?;
    x.is_finite().then_some(Some(x)).ok_or(BAD)
}

fn output(places: Vec<Value>) -> Data {
    if places.is_empty() {
        return Err(BAD.into());
    }
    Ok(json!({"format":FMT,"places":places}))
}

pub(super) fn csv(text: &str) -> Data {
    // Champs entre guillemets, doubles guillemets et sauts de ligne du fichier de lieux.
    let mut chars = text.chars().peekable();
    let mut next = || -> Result<Option<Vec<String>>, String> {
        while matches!(chars.peek(), Some('\r' | '\n')) {
            chars.next();
        }
        if chars.peek().is_none() {
            return Ok(None);
        }
        let mut row = Vec::new();
        loop {
            if row.len() >= 128 {
                return Err(BAD.into());
            }
            let mut field = String::new();
            if chars.peek() == Some(&'"') {
                chars.next();
                loop {
                    match chars.next().ok_or(BAD)? {
                        '"' if chars.peek() == Some(&'"') => {
                            chars.next();
                            field.push('"')
                        }
                        '"' => break,
                        c => field.push(c),
                    }
                }
            } else {
                while let Some(&c) = chars.peek() {
                    if matches!(c, ';' | '\n' | '\r') {
                        break;
                    }
                    if c == '"' {
                        return Err(BAD.into());
                    }
                    chars.next();
                    field.push(c)
                }
            }
            row.push(field.trim().to_owned());
            match chars.next() {
                Some(';') => (),
                Some('\n' | '\r') | None => return Ok(Some(row)),
                _ => return Err(BAD.into()),
            }
        }
    };
    let header = next()?.ok_or(BAD)?;
    let keys: Vec<_> = header.iter().map(|name| normalize(name)).collect();
    let col = |names: &[&str]| {
        let mut matches = keys
            .iter()
            .enumerate()
            .filter(|(_, key)| names.contains(&key.as_str()));
        let index = matches.next().map(|(i, _)| i);
        if matches.next().is_some() {
            return Err(BAD);
        }
        Ok(index)
    };
    // Un tableur termine souvent l’export par des lignes sans aucune valeur.
    let mut row = || loop {
        let fields = next()?;
        match &fields {
            Some(r) if r.iter().all(String::is_empty) => continue,
            Some(r) if r.len() != header.len() => return Err(BAD.to_string()),
            _ => return Ok(fields),
        }
    };
    let Some(kind) = col(&["type"])? else {
        // Tableau simple. Les coordonnées de la commune ne sont pas celles du site.
        let name = col(&["site", "nomdusite", "siteaffiche"])?.ok_or(BAD)?;
        let terms =
            col(&["termesdedetection", "termes", "alias", "ecrituresreconnues"])?.ok_or(BAD)?;
        let town = col(&["ville", "commune"])?;
        // La forme courte ne sert que si la forme précise manque.
        let site = (col(&["latitudesite"])?, col(&["longitudesite"])?);
        let (lat, lon) = if site == (None, None) {
            (col(&["latitude"])?, col(&["longitude"])?)
        } else {
            site
        };
        let mut places = Vec::new();
        let mut seen = BTreeSet::new();
        while let Some(r) = row()? {
            let field = |idx: Option<usize>| idx.map_or("", |i| r[i].as_str());
            let label = cell(&r[name])?;
            if places.len() >= 250 {
                return Err(BAD.into());
            }
            if !seen.insert(normalize(&label)) {
                return Err(twice(&label));
            }
            places.push(json!({
                "label":label, "town":cell(field(town))?, "aliases":aliases(&r[terms], true)?,
                "lat":number(field(lat))?, "lon":number(field(lon))?
            }));
        }
        return output(places);
    };

    let id = col(&["id"])?.ok_or(BAD)?;
    let town = col(&["villeid"])?.ok_or(BAD)?;
    let label = col(&["nom"])?.ok_or(BAD)?;
    let alias = col(&["alias"])?.ok_or(BAD)?;
    let lat = col(&["latitude"])?.ok_or(BAD)?;
    let lon = col(&["longitude"])?.ok_or(BAD)?;
    let mut towns = BTreeMap::new();
    let mut sites = Vec::new();
    let mut ids = BTreeSet::new();
    let mut by_name = None;
    while let Some(r) = row()? {
        let kind = normalize(&r[kind]);
        if !matches!(kind.as_str(), "ville" | "site") {
            continue;
        }
        // Les anciens tableaux ont une colonne Id vide sur toutes les lignes.
        // VilleId y désigne la commune par son nom. Ne jamais compenser un
        // identifiant inconnu par une ressemblance dans un tableau à identifiants.
        let name = cell(&r[label])?;
        let key = cell(&r[id])?;
        let legacy = key.is_empty();
        if by_name.replace(legacy).is_some_and(|old| old != legacy) {
            return Err(BAD.into());
        }
        let key = if legacy { normalize(&name) } else { key };
        if key.is_empty() {
            return Err(BAD.into());
        }
        if kind == "ville" {
            if towns.insert(key, name).is_some() {
                return Err(BAD.into());
            }
        } else {
            if sites.len() >= 250 || !ids.insert(key) {
                return Err(BAD.into());
            }
            let mut reference = cell(&r[town])?;
            if legacy && !reference.is_empty() {
                reference = normalize(&reference);
                if reference.is_empty() {
                    return Err(BAD.into());
                }
            }
            sites.push((
                reference,
                json!({
                    "label":name, "aliases":aliases(&r[alias], false)?,
                    "lat":number(&r[lat])?, "lon":number(&r[lon])?
                }),
            ));
        }
    }
    let mut places = Vec::new();
    for (id, mut site) in sites {
        site["town"] = if id.is_empty() {
            json!("")
        } else {
            json!(towns.get(&id).ok_or(BAD)?)
        };
        places.push(site)
    }
    output(places)
}

pub(super) fn recognizes(v: &Value) -> bool {
    v.get("format").is_none() && v.get("kind").is_none() && v["Settings"]["Cities"].is_object()
}

pub(super) fn parse(v: &Value) -> Data {
    if v.get("Schema")
        .is_some_and(|s| s != "glpi-pilot.configuration")
        || v.get("SchemaVersion").is_some_and(|n| n != 1)
    {
        return Err(BAD.into());
    }
    let catalog = &v["Settings"]["Cities"];
    let mut towns = BTreeMap::new();
    if let Some(cities) = catalog.get("Cities") {
        for city in cities.as_array().ok_or(BAD)? {
            let id = required(city, "Id")?;
            if towns.insert(id, required(city, "Name")?).is_some() {
                return Err(BAD.into());
            }
        }
    }
    let mut ids = BTreeSet::new();
    let mut places = Vec::new();
    for site in catalog["Sites"]
        .as_array()
        .filter(|r| r.len() <= 250)
        .ok_or(BAD)?
    {
        if !ids.insert(required(site, "Id")?) {
            return Err(BAD.into());
        }
        let town = match site.get("CityId") {
            None => "",
            Some(value) => match value.as_str().ok_or(BAD)?.trim() {
                "" => "",
                id => *towns.get(id).ok_or(BAD)?,
            },
        };
        let mut aliases = Vec::new();
        if let Some(list) = site.get("Aliases") {
            for item in list.as_array().filter(|a| a.len() <= 48).ok_or(BAD)? {
                aliases.push(item.as_str().ok_or(BAD)?.trim());
            }
        }
        let coord = |key: &str| match &site[key] {
            Value::Null => Ok(None),
            n => n.as_f64().map(Some).ok_or(BAD),
        };
        places.push(json!({
            "label":required(site, "Name")?, "aliases":aliases, "town":town,
            "lat":coord("Latitude")?, "lon":coord("Longitude")?
        }));
    }
    output(places)
}

fn required<'a>(row: &'a Value, key: &str) -> Result<&'a str, &'static str> {
    row[key]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or(BAD)
}

#[cfg(test)]
mod tests {
    use super::*;
    const HEADER: &str = "Type;Id;VilleId;Nom;Alias;Latitude;Longitude;Contact\n";

    #[test]
    fn historique_sans_identifiants_resout_uniquement_les_noms_uniques() {
        let sites =
            "Site;;ile nord;Campus;Siège | Accueil;47;2;exclu\nSite;;ÎLE-NORD;Annexe;;;;exclu\n";
        let town = "Ville;;;Île-Nord;;;;\n";
        let raw = format!("{HEADER}{sites}{town}");
        assert_eq!(
            csv(&raw).unwrap(),
            json!({"format":FMT,"places":[
                {"label":"Campus","town":"Île-Nord","aliases":["Siège","Accueil"],"lat":47.0,"lon":2.0},
                {"label":"Annexe","town":"Île-Nord","aliases":[],"lat":null,"lon":null}
            ]})
        );
        for bad in [
            raw.replace("ile nord", "Inconnue"),
            raw.replace("Ville;;;", "Ville;x;;"),
            format!("{raw}Ville;;;Ile nord;;;;\n"),
            format!("{raw}Site;;;Campus;;;;\n"),
            format!("{HEADER}Site;a;Ile Nord;Campus;;;;\nVille;b;;Ile Nord;;;;\n"),
        ] {
            assert!(csv(&bad).is_err());
        }
    }

    #[test]
    fn listes_et_cellules_encodees_sans_redecoupage() {
        let list = STANDARD.encode(r#"["Atelier | Accueil","École; Nord"]"#);
        let name = STANDARD.encode("Établissement");
        let lon = STANDARD.encode("-2,5");
        let raw = format!("{HEADER}Site;s;;{TEXT}{name};{LIST}{list};47;{TEXT}{lon};exclu\n");
        assert_eq!(
            csv(&raw).unwrap()["places"][0],
            json!({
                "label":"Établissement", "town":"", "aliases":["Atelier | Accueil","École; Nord"],
                "lat":47.0, "lon":-2.5
            })
        );
        for invalid in [
            raw.replace(&name, "!!!"),
            raw.replace(&name, "/w=="),
            raw.replace(&list, "!!!"),
            raw.replace(&list, &STANDARD.encode("[null]")),
            raw.replace(&list, &STANDARD.encode("{}")),
        ] {
            assert_eq!(csv(&invalid).unwrap_err(), BAD);
        }
    }

    #[test]
    fn tableau_simple_et_coordonnees_du_site_seul() {
        let raw = "Nom du site;Écritures reconnues;Commune;Latitude ville;Longitude ville;Latitude site;Longitude site;Adresse\r\nCampus;\"Accueil; Annexe | École\r\nAutre\";Ville;46;1;47,25;'-2,5;exclu\r\n";
        assert_eq!(
            csv(raw).unwrap()["places"][0],
            json!({
                "label":"Campus","aliases":["Accueil","Annexe","École","Autre"],"town":"Ville",
                "lat":47.25,"lon":-2.5
            })
        );
        let short = csv("Site;Termes de détection\nCampus;Annexe").unwrap();
        assert_eq!(
            short["places"][0],
            json!({
                "label":"Campus","aliases":["Annexe"],"town":"","lat":null,"lon":null
            })
        );
        assert!(csv("Site;Termes;Alias\nCampus;A;B").is_err());
        assert!(csv("Site;Termes\nCampus;A\nCAMPUS;B").is_err());
    }

    #[test]
    fn ligne_vide_de_tableur_ignoree_dans_un_tableau_simple() {
        // Fichier partagé avec WAPTEXT Config : rester sur la lecture du tableau.
        for blank in [";;\n", ";;\n;;\n"] {
            let raw = format!("Site;Alias;Commune\nCampus;Annexe;Ville\n{blank}");
            let sites = csv(&raw).unwrap();
            assert_eq!(sites["places"].as_array().unwrap().len(), 1, "{sites}");
        }
        assert!(csv("Site;Termes\nÎle Sud;A\nIle-Sud;B")
            .unwrap_err()
            .contains("« Ile-Sud »"));
    }
    #[test]
    fn coordonnees_du_tableau_simple_lues_ou_refusees_mais_jamais_perdues() {
        let raw = "Site;Alias;Latitude;Longitude\nCampus;Annexe;47,25;2,5\n";
        let place = &csv(raw).unwrap()["places"][0];
        assert_eq!((&place["lat"], &place["lon"]), (&json!(47.25), &json!(2.5)));
        // Un tableau qui distingue déjà le site de sa commune reste accepté.
        let raw = "Site;Alias;Latitude;Longitude;Latitude site;Longitude site\nCampus;Annexe;46;1;47,25;2,5\n";
        let place = &csv(raw).unwrap()["places"][0];
        assert_eq!((&place["lat"], &place["lon"]), (&json!(47.25), &json!(2.5)));
    }
    #[test]
    fn configuration_native_exclut_tout_sauf_les_lieux() {
        let data = json!({
            "Schema":"glpi-pilot.configuration","SchemaVersion":1,
            "Settings":{"Other":"exclu", "Cities":{
                "Cities":[{"Id":"c","Name":"Ville","Aliases":["exclu"]}],
                "Sites":[{"Id":"s","CityId":"c","Name":"Campus","Aliases":["Annexe"],
                    "Latitude":47.25,"Longitude":2.5,"Address":"exclu","Contact":"exclu","Code":"exclu"}],
                "Buildings":[{"SiteId":"s","Name":"exclu"}]
            }}
        });
        assert!(recognizes(&data));
        assert_eq!(
            parse(&data).unwrap(),
            json!({"format":FMT,"places":[
                {"label":"Campus","town":"Ville","aliases":["Annexe"],"lat":47.25,"lon":2.5}
            ]})
        );
        for (path, bad) in [
            ("/SchemaVersion", json!(2)),
            ("/Settings/Cities/Sites/0/CityId", json!("inconnu")),
            ("/Settings/Cities/Sites/0/Aliases", json!([null])),
            (
                "/Settings/Cities/Sites/0/Latitude",
                json!({"Other":"exclu"}),
            ),
        ] {
            let mut invalid = data.clone();
            *invalid.pointer_mut(path).unwrap() = bad;
            assert_eq!(parse(&invalid).unwrap_err(), BAD);
        }
    }
}
