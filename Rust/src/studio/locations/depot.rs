//! Fichier de lieux lu en tableau : CSV, TSV ou liste JSON dont les colonnes portent
//! d’autres noms que les nôtres. La correspondance est proposée, puis validée.
//! Une seule ligne refusée refuse tout le fichier.
use super::*;

const CAP: usize = 250;
pub(super) const FIELDS: [(&str, &str, &[&str]); 6] = [
    ("label", "Nom", &["nom", "site", "lieu", "libelle", "nomdusite", "nomdulieu", "siteaffiche", "name", "label", "batiment", "etablissement"]),
    ("aliases", "Alias", &["alias", "aliases", "autresnoms", "synonymes", "termes", "termesdedetection", "ecrituresreconnues"]),
    ("code", "Code", &["code", "codesite", "codewapt", "codedusite", "sitecode"]),
    ("town", "Commune", &["commune", "ville", "town", "city", "localite"]),
    ("lat", "Latitude", &["latitude", "lat", "latitudesite", "y"]),
    ("lon", "Longitude", &["longitude", "lon", "lng", "long", "longitudesite", "x"]),
];

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Table {
    pub name: String,
    pub heads: Vec<String>,
    /// Numéro de ligne du fichier, puis cellules.
    pub rows: Vec<(usize, Vec<String>)>,
}
fn cell(v: &Value) -> Option<String> {
    Some(match v {
        Value::Null => String::new(),
        Value::String(s) => s.trim().to_owned(),
        Value::Number(n) => n.to_string(),
        // Une liste d’alias devient un seul champ, comme dans la fiche du lieu.
        Value::Array(list) => list.iter().map(cell).collect::<Option<Vec<_>>>()?.join(" | "),
        _ => return None,
    })
}
fn json_rows(text: &str) -> Result<(Vec<String>, Vec<(usize, Vec<String>)>), String> {
    const SHAPE: &str = "Ce fichier JSON n’est pas une liste de lieux. Chaque lieu doit être un objet simple.";
    let v: Value = serde_json::from_str(text).map_err(|e| format!("Fichier JSON illisible, ligne {}.", e.line()))?;
    if !crate::master::unique_keys(text) {
        return Err("Un même nom de colonne figure deux fois dans un lieu.".into());
    }
    let list = v
        .as_array()
        .or_else(|| ["places", "lieux", "sites"].iter().find_map(|k| v[*k].as_array()))
        .ok_or(SHAPE)?;
    let mut heads: Vec<String> = Vec::new();
    for item in list {
        for key in item.as_object().ok_or(SHAPE)?.keys() {
            if !heads.contains(key) {
                heads.push(key.clone());
            }
        }
    }
    let rows = list
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let cells = heads.iter().map(|k| cell(&item[k.as_str()])).collect::<Option<Vec<_>>>();
            cells.map(|c| (i + 1, c)).ok_or_else(|| SHAPE.to_owned())
        })
        .collect::<Result<_, _>>()?;
    Ok((heads, rows))
}
fn text_rows(text: &str) -> Result<(Vec<String>, Vec<(usize, Vec<String>)>), String> {
    let first = text.lines().find(|l| !l.trim().is_empty()).unwrap_or_default();
    let split = ['\t', ';', ',']
        .into_iter()
        .max_by_key(|c| (first.matches(*c).count(), *c == ';'))
        .filter(|c| first.contains(*c))
        .ok_or("Aucune colonne trouvée. Séparez-les par une tabulation, un point-virgule ou une virgule.")?;
    let (mut out, mut row, mut field) = (Vec::new(), Vec::new(), String::new());
    let (mut line, mut start, mut quoted, mut opened) = (1, 1, false, false);
    let mut chars = text.chars().filter(|c| *c != '\r').peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if field.trim().is_empty() && !opened => {
                field.clear();
                (quoted, opened) = (true, true);
            }
            c if !quoted && (c == split || c == '\n') => {
                row.push(std::mem::take(&mut field).trim().to_owned());
                opened = false;
                if c == '\n' {
                    out.push((start, std::mem::take(&mut row)));
                    line += 1;
                    start = line;
                }
            }
            c => {
                line += usize::from(c == '\n');
                field.push(c);
            }
        }
    }
    if quoted {
        return Err(format!("Guillemet jamais refermé, à partir de la ligne {start}."));
    }
    row.push(field.trim().to_owned());
    out.push((start, row));
    out.retain(|(_, r)| r.iter().any(|c| !c.is_empty()));
    if out.is_empty() {
        return Err("Fichier vide.".into());
    }
    let heads = out.remove(0).1;
    if let Some((n, r)) = out.iter().find(|(_, r)| r.len() != heads.len()) {
        return Err(format!("Ligne {n} : {} colonnes au lieu de {}.", r.len(), heads.len()));
    }
    Ok((heads, out))
}
pub(super) fn read(name: &str, text: &str) -> Result<Table, String> {
    // Les tabulations finales sont des colonnes vides : seul le début se nettoie.
    let body = text.trim_start_matches('\u{feff}');
    let (heads, rows) = if body.trim_start().starts_with(['{', '[']) { json_rows(body.trim())? } else { text_rows(body)? };
    if rows.is_empty() {
        return Err("Aucun lieu sous la ligne de titres.".into());
    }
    if rows.len() > CAP {
        return Err(format!("{} lieux dans ce fichier. La limite est de {CAP}.", rows.len()));
    }
    if heads.len() > 64 {
        return Err("Trop de colonnes. La limite est de 64.".into());
    }
    Ok(Table { name: name.chars().filter(|c| !c.is_control()).take(120).collect(), heads, rows })
}
/// Colonne proposée pour chaque champ, dans l’ordre de `FIELDS`.
pub(super) fn guess(heads: &[String]) -> [Option<usize>; 6] {
    let keys = heads.iter().map(|h| normalize(h)).collect::<Vec<_>>();
    let mut used = BTreeSet::new();
    FIELDS.map(|(_, _, names)| {
        let i = names.iter().find_map(|n| keys.iter().position(|k| k == n)).filter(|i| !used.contains(i))?;
        used.insert(i);
        Some(i)
    })
}
/// Lieux du tableau, ou toutes les lignes refusées avec leur cause.
pub(super) fn places(t: &Table, cols: &[Option<usize>; 6]) -> Result<Value, Vec<String>> {
    if cols[0].is_none() {
        return Err(vec!["Choisissez la colonne du nom.".into()]);
    }
    let picked = cols.iter().flatten().collect::<Vec<_>>();
    if picked.iter().any(|i| **i >= t.heads.len()) || picked.iter().collect::<BTreeSet<_>>().len() != picked.len() {
        return Err(vec!["Une même colonne ne peut servir qu’à un seul champ.".into()]);
    }
    if cols[4].is_some() != cols[5].is_some() {
        return Err(vec!["Choisissez la latitude et la longitude, ou aucune des deux.".into()]);
    }
    let (mut out, mut errors) = (Vec::new(), Vec::new());
    let (mut names, mut codes) = (BTreeMap::new(), BTreeMap::new());
    for (n, r) in &t.rows {
        let at = |k: usize| cols[k].map_or("", |i| r[i].as_str());
        let mut bad = |why: String| errors.push(format!("Ligne {n} : {why}"));
        let label = at(0);
        if !clean(label) || normalize(label).is_empty() {
            bad(if label.is_empty() { "nom absent.".into() } else { "nom refusé, trop long ou avec un signe interdit.".into() });
        } else if let Some(first) = names.insert(normalize(label), *n) {
            bad(format!("« {label} » figure déjà ligne {first}."));
        }
        let code = at(2).to_ascii_uppercase();
        if !code.is_empty() && code != "-" {
            if !valid_code(&code) {
                bad(format!("code « {} » refusé. Il compte de 1 à 8 lettres ou chiffres.", code.chars().take(20).collect::<String>()));
            } else if let Some(first) = codes.insert(code.clone(), *n) {
                bad(format!("le code {code} figure déjà ligne {first}."));
            }
        }
        if !at(3).is_empty() && !clean(at(3)) {
            bad("commune refusée.".into());
        }
        let aliases = at(1).split(['|', ';', '\n']).map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>();
        if aliases.len() > 48 || aliases.iter().any(|a| !clean(a)) {
            bad("alias refusés. La limite est de 48 alias.".into());
        }
        let number = |k: usize| at(k).replace(',', ".").replace('−', "-").parse::<f64>().ok().filter(|v| v.is_finite());
        let (lat, lon) = (number(4), number(5));
        let empty = at(4).is_empty() && at(5).is_empty();
        if !empty && coords(&json!({"lat":lat,"lon":lon})).is_none() {
            bad("latitude ou longitude illisible, incomplète ou hors limites.".into());
        }
        out.push(json!({"label":label,"town":at(3),"code":code,"aliases":aliases,"lat":lat,"lon":lon}));
    }
    if errors.is_empty() { Ok(json!({"format":FMT,"places":out})) } else { Err(errors) }
}
/// Correspondance à valider, erreurs éventuelles et toutes les lignes lues.
pub(super) fn screen(t: &Table, cols: &[Option<usize>; 6], errors: &[String]) -> String {
    let mut h = format!(
        r#"<div class="lx-drop"><h3>Fichier lu · {}</h3><p>{} lieu{} dans ce fichier. Vérifiez la colonne de chaque champ. Rien n’est encore importé.</p>"#,
        esc(&t.name), t.rows.len(), if t.rows.len() > 1 { "x" } else { "" }
    );
    if !errors.is_empty() {
        let _ = write!(h, r#"<div class="ws-alert"><strong>{} erreur{} · aucun lieu importé</strong><ul>"#, errors.len(), if errors.len() > 1 { "s" } else { "" });
        for e in errors.iter().take(30) {
            let _ = write!(h, "<li>{}</li>", esc(e));
        }
        if errors.len() > 30 {
            let _ = write!(h, "<li>{} autres lignes refusées.</li>", errors.len() - 30);
        }
        h.push_str("</ul></div>");
    }
    h.push_str(r#"<form class="stack"><div class="ws-grid">"#);
    for ((key, title, _), col) in FIELDS.iter().zip(cols) {
        let _ = write!(h, r#"<label class="field"><span>{title}</span><select name="{key}"><option value="">Aucune colonne</option>"#);
        for (i, head) in t.heads.iter().enumerate() {
            let name = if head.is_empty() { format!("Colonne {}", i + 1) } else { esc(head) };
            let _ = write!(h, r#"<option value="{i}"{}>{name}</option>"#, if *col == Some(i) { " selected" } else { "" });
        }
        h.push_str("</select></label>");
    }
    h.push_str(r#"</div><div class="actions"><button class="gradient" data-op="mapPlaces">Vérifier ces lieux</button><button class="outline" data-op="cancelPlaces">Annuler</button></div></form><div class="ws-scroll"><table class="lx-file"><thead><tr><th>Ligne</th>"#);
    for (i, head) in t.heads.iter().enumerate() {
        let _ = write!(h, "<th>{}</th>", if head.is_empty() { format!("Colonne {}", i + 1) } else { esc(head) });
    }
    h.push_str("</tr></thead><tbody>");
    for (n, r) in &t.rows {
        let _ = write!(h, "<tr><td>{n}</td>");
        for c in r {
            let _ = write!(h, "<td>{}</td>", esc(c));
        }
        h.push_str("</tr>");
    }
    h.push_str("</tbody></table></div></div>");
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    fn go(text: &str) -> Result<Value, Vec<String>> {
        let t = read("lieux.csv", text).map_err(|e| vec![e])?;
        places(&t, &guess(&t.heads))
    }
    #[test]
    fn trois_formats_donnent_les_memes_lieux() {
        let want = json!({"format":FMT,"places":[
            {"label":"Campus, Nord","town":"Ville","code":"AA","aliases":["Siège","Bât. 1"],"lat":46.5,"lon":-2.25},
            {"label":"Dépôt","town":"","code":"","aliases":[],"lat":null,"lon":null}]});
        for text in [
            "Nom;Alias;Code site;Ville;Latitude;Longitude\n\"Campus, Nord\";Siège|Bât. 1;aa;Ville;46,5;-2,25\nDépôt;;;;;\n;;;;;\n",
            "\u{feff}Libellé\tAlias\tCode\tCommune\tLat\tLon\r\nCampus, Nord\tSiège|Bât. 1\tAA\tVille\t46.5\t−2.25\r\nDépôt\t\t\t\t\t",
            "Nom,Alias,Code,Commune,Latitude,Longitude\n\"Campus, Nord\",Siège|Bât. 1,AA,Ville,46.5,-2.25\nDépôt,,,,,",
            r#"[{"nom":"Campus, Nord","alias":["Siège","Bât. 1"],"code":"AA","ville":"Ville","latitude":46.5,"longitude":-2.25},{"nom":"Dépôt"}]"#,
        ] {
            assert_eq!(go(text).unwrap(), want, "{text}");
        }
    }
    #[test]
    fn un_fichier_refuse_dit_chaque_ligne_et_ne_rend_rien() {
        let errors = go("Nom;Code;Latitude;Longitude\nUn;AA;46;2\n;BB;;\nun;AA;46;\nTrois;trop-long;95;2").unwrap_err();
        assert_eq!(errors, ["Ligne 3 : nom absent.", "Ligne 4 : « un » figure déjà ligne 2.", "Ligne 4 : le code AA figure déjà ligne 2.",
            "Ligne 4 : latitude ou longitude illisible, incomplète ou hors limites.", "Ligne 5 : code « TROP-LONG » refusé. Il compte de 1 à 8 lettres ou chiffres.",
            "Ligne 5 : latitude ou longitude illisible, incomplète ou hors limites."]);
        for (text, why) in [("", "Aucune colonne"), ("Nom;Code\nUn", "Ligne 2 : 1 colonnes au lieu de 2"), ("Nom;Code\n\"Un;A", "Guillemet jamais refermé"),
            ("Nom;Code\n", "Aucun lieu"), ("[1]", "pas une liste de lieux"), ("{\"a\":1}", "pas une liste de lieux"), ("[{", "illisible, ligne 1"),
            ("A;B\nx;y", "colonne du nom"), ("Nom;Lat\nx;1", "la latitude et la longitude")] {
            let e = go(text).unwrap_err();
            assert!(e[0].contains(why), "{text} · {e:?}");
        }
        let many = format!("Nom;Code\n{}", (0..251).map(|i| format!("Lieu {i};\n")).collect::<String>());
        assert!(go(&many).unwrap_err()[0].contains("La limite est de 250"));
        let t = read("x", "Nom;Code\nUn;A").unwrap();
        assert!(places(&t, &[Some(0), Some(0), None, None, None, None]).unwrap_err()[0].contains("un seul champ"));
        assert!(places(&t, &[Some(9), None, None, None, None, None]).is_err());
    }
}
