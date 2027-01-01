//! Liste reçue, collée ou chargée : une réponse par ligne, puis les objets trouvés
//! deviennent un relevé ordinaire, déjà coché, dans la limite de la sélection.
//! Une sélection se garde sous un nom et ne revient qu’après relecture de chaque GUID.
use super::*;
use crate::feuille::{self, Sheet};
use crate::studio::escape as e;
use std::collections::HashMap;

const NAMES: &str = "selections";
/// Une recherche par ligne : au-delà, la liste se traite en plusieurs fois.
pub(super) const LINES: usize = 200;
const BOOK: usize = 20;

struct Line {
    number: u64,
    typed: String,
    state: String,
    tone: &'static str,
    found: Vec<Value>,
}
impl Line {
    fn names(&self) -> String {
        let mut names: Vec<_> = self.found.iter().take(5).map(|r| format!("{} ({})", field(r, "name"), field(r, "account"))).collect();
        match self.found.len().saturating_sub(5) {
            0 => (),
            1 => names.push("et un autre".into()),
            n => names.push(format!("et {n} autres")),
        }
        names.join(", ")
    }
}

#[derive(Default)]
pub(super) struct Listed {
    title: String,
    when: String,
    lines: Vec<Line>,
    taken: usize,
    /// Sélections gardées, lues à la demande. `None` : pas encore lues.
    book: Option<Vec<(String, usize, String)>>,
}

#[derive(Clone)]
enum Answer {
    Rows(Vec<Value>),
    Partial,
    Foreign,
    Invalid(String),
    Unknown,
}

/// Objet désigné par son GUID. `None` : il n’existe plus dans le périmètre géré.
pub(super) fn by_id(kind: &str, id: &str, read: &mut Read) -> Result<Option<Value>, String> {
    let (found, warning) = rows(
        read(&json!({"action":"DirectoryBrowse","op":"list","base":"","kind":kind,"query":format!("guid:{id}"),"prefix":false,"recursive":true}))?,
        "list",
        "",
    )?;
    let found = found.into_iter().find(|r| field(r, "id").eq_ignore_ascii_case(id) && (kind == "all" || r["kind"] == kind));
    // Une réponse coupée ne prouve pas une absence.
    if found.is_none() && !warning.is_empty() {
        return Err(warning);
    }
    Ok(found)
}

fn lookup(kind: &str, value: &str, read: &mut Read) -> Result<Answer, String> {
    let mut list = |req: Value| rows(read(&req)?, "list", "");
    let exact = |query: &str| json!({"action":"DirectoryBrowse","op":"list","base":"","kind":"all","query":query,"prefix":false,"recursive":true});
    let (request, account) = match kind {
        "guid" => {
            let id = value.trim_matches(['{', '}']);
            return Ok(Answer::Rows(by_id("all", id, read)?.into_iter().collect()));
        }
        "sid" => (exact(&format!("sid:{value}")), None),
        "account" => {
            let Some(login) = relations::account(value) else { return Ok(Answer::Foreign) };
            (exact(&login), Some(login))
        }
        "mail" | "text" | "dn" => {
            // Un compte d’ordinateur s’écrit souvent avec son « $ ».
            let value = value.trim_end_matches('$');
            if value.is_empty() {
                return Ok(Answer::Unknown);
            }
            if kind == "dn" && relations::target(value).is_none() {
                return Ok(Answer::Foreign);
            }
            (exact(value), None)
        }
        _ => return Ok(Answer::Unknown),
    };
    // Le moteur fixe les bornes. Un refus de lecture, lui, arrête toujours la liste.
    if let Err(reason) = crate::directory::validate_browse(&request) {
        return Ok(Answer::Invalid(reason));
    }
    let (mut found, mut warning) = list(request)?;
    if let Some(login) = account {
        found.retain(|r| field(r, "account").trim_end_matches('$').eq_ignore_ascii_case(login.trim_end_matches('$')));
    }
    // Une adresse, ou un nom écrit dans l’autre sens : « Martin Claire », « Martin, Claire ».
    let words = |s: &str| {
        let folded = fold(&s.replace(',', " "));
        let mut words: Vec<_> = folded.split_whitespace().map(str::to_owned).collect();
        words.sort();
        words
    };
    let typed = words(value);
    if found.is_empty() && warning.is_empty() && (kind == "mail" || kind == "text" && typed.len() > 1) {
        let request = json!({"action":"DirectoryBrowse","op":"lookup","kind":"user","query":typed.join(" "),"near":false});
        if let Err(reason) = crate::directory::validate_browse(&request) {
            return Ok(Answer::Invalid(format!("Recherche complémentaire impossible. {reason}")));
        }
        (found, warning) = list(request)?;
        found.retain(|r| match kind {
            "mail" => ["mail", "upn"].iter().any(|k| field(r, k).eq_ignore_ascii_case(value)),
            _ => ["name", "display"].iter().any(|k| words(field(r, k)) == typed),
        });
    }
    // Une réponse coupée ne prouve ni l’absence, ni l’unicité.
    Ok(if warning.is_empty() { Answer::Rows(found) } else { Answer::Partial })
}

/// Relevé d’objets désignés par leur GUID. Un objet disparu est annoncé, jamais remplacé.
pub(super) fn gather(request: &Value, read: &mut Read) -> Data {
    let ids = request["ids"].as_array().filter(|v| v.len() <= selection::LIMIT).ok_or(STALE)?;
    let (mut out, mut lost) = (Vec::new(), 0);
    for pair in ids {
        let (kind, id) = (pair[0].as_str().ok_or(STALE)?, pair[1].as_str().ok_or(STALE)?);
        match by_id(kind, id, read)? {
            Some(row) => out.push(row),
            None => lost += 1,
        }
    }
    let warning = match lost {
        0 => String::new(),
        1 => "Un objet de la liste n’existe plus dans le périmètre géré.".into(),
        n => format!("{n} objets de la liste n’existent plus dans le périmètre géré."),
    };
    Ok(json!({"op":"list","base":"","rows":out,"warning":warning}))
}

/// Une ligne par saisie. Un type inattendu, un homonyme ou un doublon se voit toujours.
fn judge(items: &[(u64, String, String)], expected: &str, read: &mut Read) -> Result<Vec<Line>, String> {
    let mut known: HashMap<(String, String), Answer> = HashMap::new();
    let mut taken: HashMap<String, u64> = HashMap::new();
    let mut out = Vec::new();
    for (number, kind, typed) in items {
        let key = (kind.clone(), fold(typed));
        let answer = match known.get(&key) {
            Some(old) => old.clone(),
            None => {
                let new = lookup(kind, typed, read)?;
                known.insert(key, new.clone());
                new
            }
        };
        let mut line = Line { number: *number, typed: typed.clone(), state: String::new(), tone: "warn", found: vec![] };
        match answer {
            Answer::Unknown => line.state = "Non reconnu".into(),
            Answer::Invalid(reason) => line.state = format!("À corriger · {reason}"),
            Answer::Foreign => line.state = "Autre domaine ou hors du périmètre géré".into(),
            Answer::Partial => line.state = "Réponse partielle, à préciser".into(),
            Answer::Rows(all) => {
                let right: Vec<_> = all.iter().filter(|r| expected == "all" || r["kind"] == expected).cloned().collect();
                match right.as_slice() {
                    [] if all.is_empty() => {
                        line.state = "Absent".into();
                        line.tone = "bad";
                    }
                    [] => {
                        line.state = "Type inattendu".into();
                        line.found = all;
                    }
                    [one] => {
                        let id = field(one, "id").to_lowercase();
                        if let Some(first) = taken.get(&id) {
                            line.state = format!("En double, même objet que la ligne {first}");
                        } else if taken.len() < selection::LIMIT {
                            line.state = "Trouvé".into();
                            line.tone = "ok";
                            taken.insert(id, *number);
                        } else {
                            line.state = format!("Trouvé, non sélectionné : limite de {} atteinte", selection::LIMIT);
                        }
                        line.found = right;
                    }
                    many => {
                        line.state = format!("{} réponses, à préciser", many.len());
                        line.found = right;
                    }
                }
            }
        }
        out.push(line);
    }
    Ok(out)
}

fn name(input: &Value, key: &str) -> Result<String, String> {
    let name = field(input, key).split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() || name.chars().count() > 60 || name.chars().any(char::is_control) {
        return Err("Donnez un nom de 1 à 60 caractères.".into());
    }
    Ok(name)
}

pub(super) fn handles(op: &str) -> bool {
    op.starts_with("adList")
}

impl State {
    /// Les objets trouvés remplacent la liste affichée, tous cochés.
    fn show_listed(&mut self, title: String, lines: Vec<Line>) -> Data {
        let chosen: Vec<Value> = lines.iter().filter(|l| l.tone == "ok").map(|l| l.found[0].clone()).collect();
        if chosen.is_empty() {
            // La liste affichée et sa sélection ne bougent pas.
            let listed = self.listed.get_or_insert_default();
            (listed.title, listed.when, listed.lines, listed.taken) = (title, stamp(), lines, 0);
            return Ok(json!({"message":"Aucun objet trouvé à sélectionner. La sélection précédente est inchangée."}));
        }
        let ids: Vec<_> = chosen.iter().map(|r| json!([r["kind"], r["id"]])).collect();
        let request = json!({"action":"DirectoryBrowse","op":"ids","base":"","ids":ids});
        // Déjà lus à l’instant : le relevé se construit sans seconde lecture.
        let mut ready = |q: &Value| {
            let row = chosen.iter().find(|r| field(q, "query").strip_prefix("guid:") == Some(field(r, "id"))).ok_or(STALE)?;
            Ok(json!({"op":"list","base":"","rows":[row]}))
        };
        self.live_branch(0)?;
        self.branch = 0;
        self.search(request, &mut ready, false, None)?;
        self.selection.take(&chosen);
        let listed = self.listed.get_or_insert_default();
        (listed.title, listed.when, listed.lines, listed.taken) = (title, stamp(), lines, chosen.len());
        Ok(json!({}))
    }

    fn list_read(&mut self, input: &Value, read: &mut Read) -> Data {
        let expected = field(input, "expected");
        if !matches!(expected, "all" | "user" | "computer" | "group") {
            return Err(STALE.into());
        }
        let raw: Vec<(u64, String, String)> = serde_json::from_str(field(input, "lines")).map_err(|_| STALE)?;
        if raw.is_empty() {
            return Err("Collez au moins un nom, un compte, un nom DNS ou un GUID.".into());
        }
        if raw.len() > LINES {
            return Err(format!("{LINES} lignes au plus à la fois. Celle-ci en compte {}. Coupez la liste.", raw.len()));
        }
        if raw.iter().any(|(_, kind, v)| kind.len() > 10 || v.chars().count() > 1024 || v.chars().any(char::is_control)) {
            return Err(STALE.into());
        }
        let lines = judge(&raw, expected, read)?;
        self.show_listed("Liste collée".into(), lines)
    }

    fn list_book(&mut self, doc: &Value) {
        let book = doc[NAMES].as_array().into_iter().flatten();
        let book = book.map(|s| (field(s, "name").into(), s["rows"].as_array().map_or(0, Vec::len), field(s, "at").into())).collect();
        self.listed.get_or_insert_default().book = Some(book);
    }

    fn list_recall(&mut self, input: &Value, read: &mut Read) -> Data {
        let (_, doc) = desk::fetch(read)?;
        let wanted = field(input, "key");
        let saved = doc[NAMES].as_array().into_iter().flatten().find(|s| field(s, "name") == wanted);
        let Some(saved) = saved.and_then(|s| s["rows"].as_array()).filter(|r| r.len() <= selection::LIMIT) else {
            self.list_book(&doc);
            return Err("Cette sélection n’est plus dans l’espace local.".into());
        };
        let mut lines = Vec::new();
        for (i, was) in saved.iter().enumerate() {
            let (kind, id) = (field(was, "kind"), field(was, "id"));
            let found: Vec<_> = by_id(kind, id, read)?.into_iter().collect();
            let (state, tone) = match found.as_slice() {
                [now] if now["name"] == was["name"] && now["account"] == was["account"] => ("Trouvé", "ok"),
                [_] => ("Trouvé, renommé depuis l’enregistrement", "ok"),
                _ => ("Absent, ce GUID n’existe plus dans le périmètre géré", "bad"),
            };
            lines.push(Line { number: i as u64 + 1, typed: format!("{} ({})", field(was, "name"), field(was, "account")), state: state.into(), tone, found });
        }
        let title = format!("Sélection « {wanted} »");
        self.list_book(&doc);
        self.show_listed(title, lines)
    }

    fn list_save(&mut self, input: &Value, read: &mut Read) -> Data {
        let name = name(input, "name")?;
        let list = self.current().filter(|_| self.tab == "search").ok_or(STALE)?;
        let rows: Vec<_> = list
            .rows
            .iter()
            .filter(|r| self.selection.contains(r))
            .map(|r| json!({"kind":r["kind"],"id":r["id"],"name":r["name"],"account":r["account"]}))
            .collect();
        if rows.is_empty() {
            return Err("Cochez au moins un objet avant de garder la sélection.".into());
        }
        let (revision, mut doc) = desk::fetch(read)?;
        let mut all = doc[NAMES].as_array().cloned().unwrap_or_default();
        if all.iter().any(|s| fold(field(s, "name")) == fold(&name)) {
            return Err("Ce nom est déjà pris. Choisissez-en un autre ou retirez l’ancienne sélection.".into());
        }
        if all.len() >= BOOK {
            return Err(format!("{BOOK} sélections au plus. Retirez-en une avant d’en garder une autre."));
        }
        let count = rows.len();
        all.push(json!({"name":name,"at":stamp(),"rows":rows}));
        doc[NAMES] = json!(all);
        desk::store(read, revision, &doc)?;
        self.list_book(&doc);
        Ok(json!({"message":format!("Sélection « {name} » gardée sur ce poste, {count} {}.", if count == 1 { "objet" } else { "objets" })}))
    }

    fn list_forget(&mut self, input: &Value, read: &mut Read) -> Data {
        let (revision, mut doc) = desk::fetch(read)?;
        let all = doc[NAMES].as_array_mut().ok_or(STALE)?;
        let before = all.len();
        all.retain(|s| field(s, "name") != field(input, "key"));
        if all.len() == before {
            return Err(STALE.into());
        }
        desk::store(read, revision, &doc)?;
        self.list_book(&doc);
        Ok(json!({"message":"Sélection retirée de ce poste. L’annuaire n’a pas changé."}))
    }

    pub(super) fn list_action(&mut self, op: &str, input: &Value, read: &mut Read) -> Data {
        let want: &[&str] = match op {
            "adListRead" => &["lines", "expected"],
            "adListSave" => &["name"],
            "adListRecall" | "adListForget" => &["key"],
            _ => &[],
        };
        if self.tab != "search" || input.as_object().map(|o| o.len()) != Some(1 + want.len()) || want.iter().any(|k| !input[*k].is_string()) {
            return Err(STALE.into());
        }
        match op {
            "adListRead" => return self.list_read(input, read),
            "adListSave" => return self.list_save(input, read),
            "adListRecall" => return self.list_recall(input, read),
            "adListForget" => return self.list_forget(input, read),
            "adListBook" => {
                let (_, doc) = desk::fetch(read)?;
                self.list_book(&doc);
            }
            "adListReport" => return Ok(json!({"export":self.listed.as_ref().filter(|l| !l.lines.is_empty()).ok_or(STALE)?.report()})),
            "adListClose" => {
                if let Some(l) = self.listed.as_mut() {
                    l.lines.clear();
                }
            }
            _ => return Err(STALE.into()),
        }
        Ok(json!({}))
    }

    /// Saisie, résultats ligne par ligne et sélections gardées, au-dessus de la liste.
    pub(super) fn listed_panel(&self, out: &mut String) {
        let empty = Listed::default();
        let l = self.listed.as_ref().unwrap_or(&empty);
        let _ = write!(
            out,
            r#"<details class="ad-paste"><summary>Coller une liste ou reprendre une sélection</summary><form class="stack ad-paste-form"><label class="field"><span>Un nom, un compte, un nom DNS ou un GUID par ligne, {LINES} au plus</span><textarea name="text" rows="5" maxlength="60000" required spellcheck="false"></textarea></label><div class="actions"><label class="field"><span>Type attendu</span><select name="expected"><option value="all">Tous</option><option value="user">Utilisateurs</option><option value="computer">Ordinateurs</option><option value="group">Groupes</option></select></label><button class="soft" data-op="adListRead">Chercher ces lignes</button></div></form><div class="ad-paste-book">"#
        );
        match &l.book {
            None => out.push_str(r#"<button class="outline" data-op="adListBook">Voir les sélections gardées</button>"#),
            Some(book) if book.is_empty() => out.push_str("<p>Aucune sélection gardée sur ce poste.</p>"),
            Some(book) => {
                out.push_str("<h3>Sélections gardées sur ce poste</h3><ul>");
                for (name, count, at) in book {
                    let name = e(name);
                    let _ = write!(
                        out,
                        r#"<li><span><strong>{name}</strong><small>{count} {} · {}</small></span><button class="outline" data-op="adListRecall" data-key="{name}">Vérifier et reprendre</button><button class="link" data-op="adListForget" data-key="{name}" aria-label="Retirer la sélection {name}">Retirer</button></li>"#,
                        if *count == 1 { "objet" } else { "objets" },
                        crate::formats::text(at)
                    );
                }
                out.push_str("</ul>");
            }
        }
        if self.selection.len() > 0 {
            out.push_str(r#"<form class="actions ad-paste-save"><label class="field"><span>Garder la sélection cochée sous un nom</span><input name="name" maxlength="60" required autocomplete="off"></label><button class="outline" data-op="adListSave">Garder</button></form>"#);
        }
        out.push_str("</div></details>");
        if l.lines.is_empty() {
            return;
        }
        let _ = write!(
            out,
            r#"<details class="ad-listed" open><summary>{} · {}</summary><p class="note"><span>Lu le {}. Chaque ligne garde son résultat. Seuls les objets trouvés une seule fois sont cochés.</span></p>"#,
            e(&l.title),
            l.summary(),
            crate::formats::text(&l.when)
        );
        let mut sheet = Sheet::new("ad-listed", "Résultat ligne par ligne", &[("line", "Ligne"), ("typed", "Saisie"), ("state", "Résultat"), ("found", "Objet"), ("unit", "Emplacement")]).scope(format!("{} {}", l.title, l.when)).wrap();
        for (i, line) in l.lines.iter().enumerate() {
            let unit = if let [one] = line.found.as_slice() { relations::unit(field(one, "dn")) } else { String::new() };
            sheet.row(i, Value::Null, false, vec![json!(line.number), json!(line.typed), feuille::tag(&line.state, line.tone), json!(line.names()), json!(unit)]);
        }
        sheet.write(out);
        out.push_str(r#"<div class="actions"><button class="outline" data-op="adListReport">Enregistrer en texte</button><button class="link" data-op="adListClose">Fermer ce résultat</button></div></details>"#);
    }
}

impl Listed {
    fn summary(&self) -> String {
        let count = |f: &dyn Fn(&Line) -> bool| self.lines.iter().filter(|l| f(l)).count();
        let mut parts = vec![format!("{} {}", self.taken, if self.taken < 2 { "sélectionné" } else { "sélectionnés" })];
        for (n, word) in [
            (count(&|l| l.state.starts_with("Absent")), "absent"),
            (count(&|l| l.state.starts_with("En double")), "en double"),
            (count(&|l| l.state.ends_with("à préciser")), "à préciser"),
            (count(&|l| l.state == "Type inattendu"), "d’un autre type"),
            (count(&|l| l.state == "Non reconnu" || l.state.starts_with("Autre domaine") || l.state.starts_with("À corriger")), "hors recherche"),
            (count(&|l| l.state.starts_with("Trouvé, non")), "au-delà de la limite"),
        ] {
            if n > 0 {
                parts.push(format!("{n} {word}{}", if word == "absent" && n > 1 { "s" } else { "" }));
            }
        }
        parts.join(" · ")
    }
    fn report(&self) -> String {
        let mut out = format!("{} · {}\r\n{}\r\nLigne\tSaisie\tRésultat\tObjet\r\n", self.title, crate::formats::plain(&self.when), self.summary());
        for l in &self.lines {
            let _ = write!(out, "{}\t{}\t{}\t{}\r\n", l.number, cell(&l.typed), l.state, cell(&l.names()));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(id: &str) -> Value {
        json!({"id":id,"kind":"user","name":id,"account":id,"dn":format!("CN={id},{}", crate::enterprise::active().scope)})
    }

    #[test]
    fn au_dela_de_cent_objets_le_reste_se_voit_sans_se_cocher() {
        let items: Vec<_> = (1..=103).map(|i| (i, "text".to_owned(), format!("u{i}"))).collect();
        let mut asked = 0;
        let lines = judge(&items, "all", &mut |q| {
            asked += 1;
            Ok(json!({"op":"list","base":"","rows":[user(field(q, "query"))]}))
        })
        .unwrap();
        assert_eq!((asked, lines.iter().filter(|l| l.tone == "ok").count()), (103, 100));
        assert!(lines[102].state.contains("limite de 100"));
        let l = Listed { title: "Liste collée".into(), when: stamp(), taken: 100, lines, book: None };
        assert!(l.summary().ends_with("3 au-delà de la limite") && l.report().contains("103\tu103\tTrouvé, non sélectionné"));
    }

    #[test]
    fn une_liste_collee_gardee_ne_prouve_aucune_absence() {
        assert!(desk::audit::narrowed(&json!({"criteria":{"search":{"op":"ids","base":"","ids":[["user","a"]]}}})));
    }

    #[test]
    fn une_reponse_coupee_ne_vaut_ni_absent_ni_unique() {
        for rows in [json!([]), json!([user("a")])] {
            let items = [(1, "text".to_owned(), "a".to_owned())];
            let lines = judge(&items, "all", &mut |_| Ok(json!({"op":"list","base":"","rows":rows,"partial":true}))).unwrap();
            assert!(lines[0].state.starts_with("Réponse partielle") && lines[0].tone != "ok");
        }
        assert!(by_id("user", "a", &mut |_| Ok(json!({"op":"list","base":"","rows":[],"partial":true}))).is_err());
        // Une lecture refusée arrête tout : aucune ligne ne passe pour absente.
        assert!(judge(&[(1, "text".into(), "a".into())], "all", &mut |_| Err("Refus".into())).is_err());
    }
}
