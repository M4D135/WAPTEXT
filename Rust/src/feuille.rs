//! Lignes d’une vue, remises à la page en JSON à la place d’un tableau HTML. La page n’en dessine que ce
//! qui se voit, les trie et les filtre sans rien redemander. Les boutons gardent leur opération et leur
//! clé : Rust contrôle chaque demande comme avant.
use serde_json::{json, Value};
use std::fmt::Write;

pub(crate) struct Sheet {
    id: &'static str,
    label: String,
    columns: Vec<Value>,
    rows: Vec<Value>,
    /// Opération qui coche ou décoche. Sans elle, la liste n’a pas de cases.
    pick: Option<&'static str>,
    /// Recherche ou objet dont vient la liste. Un autre repart sans filtre.
    scope: String,
    /// Dit, dès qu’un filtre de colonne est posé, quelles commandes n’en tiennent pas compte.
    note: &'static str,
    /// Ligne dont la fiche est ouverte à côté.
    current: Option<usize>,
    /// Numéro du relevé montré. Zéro pour une liste sans relevé.
    reading: u64,
    /// Une courte liste montre ses phrases en entier. Une longue garde une hauteur de ligne.
    wrap: bool,
}

/// Date telle qu’une lecture l’a écrite. Un texte illisible reste du texte.
pub(crate) fn date(raw: &str) -> Value {
    instant(&crate::formats::cell(raw)).unwrap_or_else(|| json!(raw))
}
pub(crate) fn at(seconds: i64) -> Value {
    instant(&crate::formats::at(&json!(seconds))).unwrap_or(Value::Null)
}
/// L’instant que porte une date déjà balisée pour une vue.
fn instant(html: &str) -> Option<Value> {
    let (at, _) = html.split_once("datetime=\"")?.1.split_once('"')?;
    Some(json!({"d":at}))
}
/// Texte qui porte une commande de la vue.
pub(crate) fn command(op: &str, key: impl ToString, text: &str, hint: &str) -> Value {
    json!({"t":text,"o":op,"k":key.to_string(),"h":hint})
}
/// Texte court dont le détail se lit au survol, comme un chemin complet.
pub(crate) fn hinted(text: &str, hint: &str) -> Value {
    json!({"t":text,"h":hint})
}
/// Phrases d’une même case. Chacune prend sa ligne quand la liste les montre en entier.
pub(crate) fn lines(said: &[String]) -> Value {
    match said {
        [] => Value::Null,
        [one] => json!(one),
        all => json!(format!("{}.", all.join(".
"))),
    }
}
/// Constat coloré : « ok », « warn », « bad » ou rien.
pub(crate) fn tag(text: &str, tone: &str) -> Value {
    json!({"t":text,"g":tone})
}

impl Sheet {
    pub fn new(id: &'static str, label: impl Into<String>, columns: &[(&str, &str)]) -> Self {
        let columns = columns.iter().map(|(key, title)| json!([key, title])).collect();
        Self { id, label: label.into(), columns, rows: vec![], pick: None, scope: String::new(), note: "", current: None, reading: 0, wrap: false }
    }
    pub fn pick(mut self, op: &'static str) -> Self {
        self.pick = Some(op);
        self
    }
    pub fn scope(mut self, scope: String) -> Self {
        self.scope = scope;
        self
    }
    pub fn note(mut self, note: &'static str) -> Self {
        self.note = note;
        self
    }
    /// La page marque cette ligne et la garde sous les yeux.
    pub fn current(mut self, key: Option<usize>) -> Self {
        self.current = key;
        self
    }
    /// Un relevé retrouvé après un détour rend ses filtres de colonnes et sa ligne.
    pub fn reading(mut self, number: u64) -> Self {
        self.reading = number;
        self
    }
    pub fn wrap(mut self) -> Self {
        self.wrap = true;
        self
    }
    /// `key` retrouve la ligne d’un rendu à l’autre. `object` décrit la cible du clic droit.
    pub fn row(&mut self, key: impl ToString, object: Value, picked: bool, cells: Vec<Value>) {
        let mut row = json!({"k":key.to_string(),"c":cells});
        if !object.is_null() {
            row["o"] = object;
        }
        if picked {
            row["p"] = json!(true);
        }
        self.rows.push(row);
    }
    pub fn write(self, out: &mut String) {
        let mut sheet = json!({"id":self.id,"label":self.label,"columns":self.columns,"rows":self.rows,"scope":self.scope,"note":self.note});
        if let Some(op) = self.pick {
            sheet["pick"] = json!(op);
        }
        if let Some(key) = self.current {
            sheet["at"] = json!(key.to_string());
        }
        if self.reading > 0 {
            sheet["reading"] = json!(self.reading);
        }
        if self.wrap {
            sheet["wrap"] = json!(true);
        }
        // Le JSON voyage dans du HTML : ces trois signes ne peuvent ni fermer la balise ni devenir une entité.
        let text = sheet.to_string();
        let text = text.replace('&', "\\u0026").replace('<', "\\u003c").replace('>', "\\u003e");
        let _ = write!(out, r#"<pre class="wx-sheet">{text}</pre>"#);
    }
}

/// Feuilles d’un rendu, dans l’ordre où il les montre.
#[cfg(test)]
pub(crate) fn sheets(html: &str) -> Vec<Value> {
    let parts = html.split(r#"<pre class="wx-sheet">"#).skip(1);
    parts.map(|p| serde_json::from_str(p.split("</pre>").next().unwrap()).unwrap()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn un_nom_ne_sort_jamais_de_la_feuille() {
        let mut sheet = Sheet::new("essai", "Essai", &[("name", "Nom"), ("seen", "Vu")]).pick("adPick").current(Some(3)).reading(7);
        let name = "</pre><script>&quot;\"'";
        sheet.row(3, json!({"name":name}), true, vec![command("peek", 3, name, ""), date("30/12/2026 10:22:05")]);
        sheet.row(4, Value::Null, false, vec![json!("PC-4"), date("jamais")]);
        let mut out = String::new();
        sheet.write(&mut out);
        assert_eq!((out.matches('<').count(), out.matches('>').count(), out.contains('&')), (2, 2, false));
        let read = &sheets(&out)[0];
        assert_eq!(read["rows"][0]["c"][0]["t"], name);
        assert_eq!(read["rows"][0]["c"][1]["d"], "2026-12-30T10:22:05");
        assert_eq!(read["rows"][0]["p"], true);
        assert_eq!(read["rows"][1]["c"], json!(["PC-4", "jamais"]));
        assert!(read["rows"][1]["o"].is_null() && read["rows"][1]["p"].is_null());
        assert_eq!((&read["at"], &read["reading"]), (&json!("3"), &json!(7)));
        let mut out = String::new();
        Sheet::new("essai", "Essai", &[]).current(None).write(&mut out);
        assert!(sheets(&out)[0]["at"].is_null() && sheets(&out)[0]["reading"].is_null());
        assert_eq!(at(0)["d"], "1970-01-01T00:00:00Z");
        let said = |list: &[&str]| lines(&list.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>());
        assert_eq!([said(&[]), said(&["Seul"]), said(&["Un", "Deux"])], [Value::Null, json!("Seul"), json!("Un.
Deux.")]);
    }
}
