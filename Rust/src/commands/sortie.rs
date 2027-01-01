//! Un tableau par lecture, pour les scripts et le tableur. Les colonnes portent les noms de fields.
use super::FIELDS;
use serde_json::Value;

const ONE: &str = "--csv ne rend qu’un tableau. Gardez une seule commande.";

pub(crate) struct Tableau {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
}
fn cell(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
}
/// Tableau d’une réponse : colonnes fixées par la commande, jamais déduites des données lues.
pub(crate) fn tableau(o: &Value) -> Tableau {
    let fields: Vec<&str> = FIELDS.iter().map(|f| f.0).collect();
    let with = |first: &[&'static str]| -> Vec<&str> { first.iter().copied().chain(fields.iter().copied()).collect() };
    let pairs = |key: &str, order: &[&str], columns: [&str; 2]| Tableau {
        columns: columns.map(str::to_owned).into(),
        rows: order
            .iter()
            .filter(|k| !o[key][**k].is_null())
            .map(|k| vec![(*k).to_owned(), cell(&o[key][*k])])
            .collect(),
    };
    let (key, columns) = match crate::string(&o["name"]) {
        "hosts.find" | "hosts.empty" => ("rows", fields.clone()),
        "hosts.silent" => ("rows", with(&["days"])),
        "hosts.duplicates" => ("rows", with(&["shared", "value"])),
        "hosts.compare" => ("rows", vec!["field", "left", "right", "state"]),
        "fields.empty" => ("rows", vec!["field", "missing", "total"]),
        "sites.errors" => ("rows", vec!["site", "error", "upgrade", "total"]),
        "hosts.stats" | "sites.list" => ("groups", vec!["value", "count"]),
        "waves.plan" => ("waves", vec!["title", "size", "sites"]),
        "campaign.plan" => ("waves", vec!["title", "size", "sites", "actions"]),
        "commands" | "help" if o["rows"].is_array() => ("rows", vec!["command", "usage", "summary", "example"]),
        "fields" => ("rows", vec!["field"]),
        "commands.log" => ("rows", vec!["ts","app","revision","id","name","origin","status"]),
        "pages" | "workspace.sections" => ("rows", vec!["page"]),
        "inventory.summary" => return pairs("value", &["total","ok","upgrade","error","other"], ["state","count"]),
        "inventory.count" => return Tableau {
            columns: vec!["count".into()],
            rows: vec![vec![cell(&o["value"])]],
        },
        "list.convert" => ("rows", vec!["name"]),
        "bench" => ("rows", vec!["label", "command", "median_us", "p95_us"]),
        "check" => ("rows", vec!["step", "state", "detail"]),
        "hosts.show" => return pairs("host", &fields, ["field", "value"]),
        "selection.audit" => {
            return pairs("eligibility", &["ready", "offline", "unknown", "ambiguous", "invalid"], ["state", "count"])
        }
        "config" => {
            return pairs("facts", &["portable", "sites", "preprod", "unlocated", "widgets"], ["field", "value"])
        }
        "hosts.count" => {
            return Tableau {
                columns: vec!["count".into(), "total".into()],
                rows: vec![vec![cell(&o["count"]), cell(&o["total"])]],
            }
        }
        // Une phrase reste une phrase : une ligne de texte par ligne.
        _ => {
            return Tableau {
                columns: vec!["text".into()],
                rows: crate::string(&o["text"]).lines().map(|l| vec![l.to_owned()]).collect(),
            }
        }
    };
    Tableau {
        rows: o[key]
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| columns.iter().map(|c| cell(&r[*c])).collect())
            .collect(),
        columns: columns.into_iter().map(str::to_owned).collect(),
    }
}
/// Points-virgules, guillemets et formules neutralisées comme dans les exports de la console,
/// sans marque d’ordre des octets : un script lit la première colonne sous son vrai nom.
pub(crate) fn csv(data: &Value) -> Result<String, String> {
    let t = if data["measures"].is_array() {
        tableau(&serde_json::json!({"name":"bench","rows":data["measures"]}))
    } else {
        match data["outputs"].as_array().map(Vec::as_slice) {
            Some([one]) => tableau(one),
            _ => return Err(ONE.into()),
        }
    };
    let quote = |c: &String| crate::desktop::quote(&crate::terminal::plain(c));
    let line = |cells: &[String]| cells.iter().map(quote).collect::<Vec<_>>().join(";");
    Ok(std::iter::once(&t.columns)
        .chain(&t.rows)
        .map(|r| line(r))
        .collect::<Vec<_>>()
        .join("\r\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn tableau_lisible_par_un_script_et_par_un_tableur() {
        let one = json!({"name":"hosts.find","rows":[{"name":"=PC \"A\"","site":"VA;AM","status":"OK\u{202e}","uuid":""}]});
        let table = csv(&json!({"outputs":[one]})).unwrap();
        let (head, row) = table.split_once("\r\n").unwrap();
        assert!(head.starts_with("\"name\";\"fqdn\";\"uuid\";\"site\""));
        assert!(row.starts_with("\"'=PC \"\"A\"\"\";\"\";\"\";\"VA;AM\""), "{row}");
        assert!(!row.contains('\u{202e}'));
        for outputs in [json!([]), json!([one, one]), Value::Null] {
            assert_eq!(csv(&json!({"outputs":outputs})).unwrap_err(), ONE);
        }
        // Une phrase sur plusieurs lignes donne une ligne par ligne, dans une seule colonne.
        let text = csv(&json!({"outputs":[{"name":"version","text":"A\nB"}]})).unwrap();
        assert_eq!(text, "\"text\"\r\n\"A\"\r\n\"B\"");
        let bench = csv(&json!({"measures":[{"label":"Filtre","command":"x","median_us":12.5,"p95_us":20}],"outputs":[{},{}]})).unwrap();
        assert_eq!(bench, "\"label\";\"command\";\"median_us\";\"p95_us\"\r\n\"Filtre\";\"x\";\"12.5\";\"20\"");
    }
}
