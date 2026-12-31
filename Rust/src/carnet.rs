//! Carnet du technicien, gardé sur ce PC : notes, étiquettes, rappels et garanties.
//! Rien ne part vers WAPT ni vers l’annuaire. Une écriture porte la révision lue : si une autre
//! fenêtre a écrit entre-temps, la demande est refusée et le carnet reste intact.
use crate::coffre::{Coffre, Usage};
use crate::queries::extended::real_serial;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use time::{Date, Month};

type Res<T> = Result<T, String>;
static LOCK: Mutex<()> = Mutex::new(());
const CHANGED: &str = "Le carnet a changé dans une autre fenêtre. Relisez-le, puis recommencez. Rien n’a été écrit.";
const DAMAGED: &str = "Carnet illisible. Effacez-le dans Réglages pour repartir.";
const FILE: &str = "Fichier illisible. Enregistrez-le en CSV avec une ligne d’en-têtes.";
const FILE_LIMIT: usize = 5 * 1024 * 1024;
const LABELS: [&str; 5] = ["", "pret", "reparation", "stock", "suivre"];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Book {
    Notes,
    Warranties,
    /// Ce qui a résolu l’échec d’un paquet, par paquet et par cause.
    Solutions,
}
impl Book {
    fn read(v: &Value) -> Res<Self> {
        match v.as_str() {
            Some("notes") => Ok(Self::Notes),
            Some("warranties") => Ok(Self::Warranties),
            Some("solutions") => Ok(Self::Solutions),
            _ => Err("Registre inconnu.".into()),
        }
    }
    fn usage(self) -> Usage {
        match self {
            Self::Notes => Usage::Carnet,
            Self::Warranties => Usage::Garanties,
            Self::Solutions => Usage::Solutions,
        }
    }
    fn limit(self) -> usize {
        match self {
            Self::Notes => 5_000,
            Self::Warranties => 20_000,
            Self::Solutions => 2_000,
        }
    }
    /// Une seule note par poste ou par compte, une seule garantie par numéro de série.
    fn key(self, row: &Value) -> Res<String> {
        if self == Self::Warranties {
            return serial(&row["serial"]);
        }
        if self == Self::Solutions {
            let [package, cause] = ["package", "cause"].map(|k| row[k].as_str().unwrap_or("").trim().to_lowercase());
            if !crate::deploy::valid_package(&package) || !(2..=20).contains(&cause.len()) || !cause.bytes().all(|c| c.is_ascii_lowercase()) {
                return Err("Paquet ou cause non reconnus. Rien n’a été enregistré.".into());
            }
            return Ok(format!("{package}\n{cause}"));
        }
        let kind = row["kind"].as_str().filter(|k| ["host", "user", "computer"].contains(k)).ok_or("Type de fiche inconnu.")?;
        let id = row["id"].as_str().unwrap_or("").trim();
        if !(8..=128).contains(&id.len()) || !id.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_.:".contains(&c)) {
            return Err("Identifiant absent ou douteux. Une note a besoin d’une fiche bien identifiée.".into());
        }
        Ok(format!("{kind}:{}", id.to_ascii_lowercase()))
    }
    fn check(self, row: &Value, previous: Option<&Value>, today: &str) -> Res<Value> {
        let since = previous.and_then(|p| p["created"].as_str()).unwrap_or(today);
        if self == Self::Warranties {
            let (bought, end) = (day(&row["bought"])?, day(&row["end"])?);
            let (supplier, note) = (line(&row["supplier"], 120, "Fournisseur")?, line(&row["note"], 240, "Note")?);
            if !bought.is_empty() && !end.is_empty() && end < bought {
                return Err("La fin de garantie précède la date d’achat.".into());
            }
            if [&bought, &end, &supplier, &note].iter().all(|v| v.is_empty()) {
                return Err("Indiquez au moins une date, un fournisseur ou une note.".into());
            }
            return Ok(json!({"serial":serial(&row["serial"])?,"bought":bought,"end":end,"supplier":supplier,"note":note,
                "uuid":line(&row["uuid"], 128, "Identifiant")?,"created":since,"updated":today}));
        }
        if self == Self::Solutions {
            let text = words(&row["text"], 1_000, "Solution", true)?;
            if text.is_empty() {
                return Err("Écrivez la solution avant de l’enregistrer.".into());
            }
            return Ok(json!({"package":row["package"].as_str().unwrap_or("").trim(),"cause":row["cause"].as_str().unwrap_or("").trim(),
                "text":text,"created":since,"updated":today}));
        }
        let label = row["label"].as_str().unwrap_or("");
        if !LABELS.contains(&label) {
            return Err("Étiquette inconnue.".into());
        }
        let (text, reminder) = (words(&row["text"], 2_000, "Note", true)?, day(&row["reminder"])?);
        if text.is_empty() && label.is_empty() && reminder.is_empty() {
            return Err("Écrivez une note, choisissez une étiquette ou une date de rappel.".into());
        }
        Ok(json!({"kind":row["kind"],"id":row["id"].as_str().unwrap_or("").trim(),"name":line(&row["name"], 256, "Nom")?,
            "label":label,"text":text,"reminder":reminder,"created":since,"updated":today}))
    }
}

fn words(v: &Value, max: usize, title: &str, lines: bool) -> Res<String> {
    let text = match v {
        Value::Null => "",
        v => v.as_str().ok_or_else(|| format!("{title} : texte attendu."))?,
    };
    let text = text.replace("\r\n", "\n");
    let text = text.trim();
    let odd = |c: char| c.is_control() && !(lines && matches!(c, '\n' | '\t')) || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}');
    if text.contains(odd) {
        return Err(format!("{title} : caractère invisible refusé."));
    }
    if text.chars().count() > max {
        return Err(format!("{title} : {max} caractères au plus."));
    }
    Ok(text.to_owned())
}
fn line(v: &Value, max: usize, title: &str) -> Res<String> {
    words(v, max, title, false)
}
fn serial(v: &Value) -> Res<String> {
    let key: String = v.as_str().unwrap_or("").split_whitespace().collect::<String>().to_uppercase();
    // Un numéro écrit par défaut par le fabricant désignerait plusieurs machines.
    if !key.chars().all(|c| c.is_ascii_graphic()) || !(4..=64).contains(&key.len()) || !real_serial(&key) {
        return Err("Numéro de série absent, trop court ou générique.".into());
    }
    Ok(key)
}
/// « AAAA-MM-JJ », ou vide. Une date impossible est refusée, jamais corrigée.
fn day(v: &Value) -> Res<String> {
    let text = line(v, 10, "Date")?;
    if text.is_empty() {
        return Ok(text);
    }
    let parts: Vec<_> = text.split('-').collect();
    let [y, m, d] = parts[..] else { return Err(format!("Date illisible : {text}.")) };
    date(y, m, d).ok_or_else(|| format!("Date illisible : {text}."))
}
fn date(y: &str, m: &str, d: &str) -> Option<String> {
    let int = |s: &str, max: usize| (1..=max).contains(&s.len()).then(|| s.bytes().all(|c| c.is_ascii_digit()).then(|| s.parse::<u16>().ok()).flatten()).flatten();
    let (year, month, day) = (int(y, 4).filter(|y| (1990..=2100).contains(y))?, int(m, 2)?, int(d, 2)?);
    let date = Date::from_calendar_date(year.into(), Month::try_from(month as u8).ok()?, day as u8).ok()?;
    Some(format!("{:04}-{:02}-{:02}", date.year(), date.month() as u8, date.day()))
}

fn load(book: Book, owner: &str) -> Res<(u64, Vec<Value>)> {
    let Some(kept) = Coffre::profile()?.read(book.usage(), owner)? else { return Ok((0, vec![])) };
    let revision = kept.value["revision"].as_u64().ok_or(DAMAGED)?;
    let Some(Value::Array(rows)) = kept.value.get("rows").cloned() else { return Err(DAMAGED.into()) };
    Ok((revision, rows))
}
fn save(book: Book, owner: &str, revision: u64, rows: Vec<Value>) -> Res<Value> {
    let value = json!({"revision":revision + 1,"rows":rows});
    Coffre::profile()?.write(book.usage(), owner, &value)?;
    Ok(value)
}
fn held() -> std::sync::MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Un carnet par serveur et par compte WAPT. Celui d’un autre compte ne s’ouvre pas.
fn owner(identity: &Value) -> Res<String> {
    let [server, user] = ["server", "user"].map(|k| identity[k].as_str().unwrap_or("").trim());
    if server.is_empty() || user.is_empty() {
        return Err("Connectez-vous au serveur WAPT.".into());
    }
    Ok(format!("{server}\n{user}"))
}
fn today() -> String {
    let now = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    format!("{:04}-{:02}-{:02}", now.year(), now.month() as u8, now.day())
}
/// Notes, étiquettes et rappels du compte connecté.
pub(crate) fn notes(identity: &Value) -> Res<Value> {
    let owner = owner(identity)?;
    let _held = held();
    let (revision, rows) = load(Book::Notes, &owner)?;
    Ok(json!({"revision":revision,"rows":rows}))
}
/// Écrire ou retirer une note. La page ne choisit ni le registre, ni le propriétaire, ni la date.
pub(crate) fn note(identity: &Value, v: &Value) -> Res<Value> {
    let asked = json!({"book":"notes","revision":v["revision"],"op":v["op"],"row":v["row"]});
    change(&owner(identity)?, &asked, &today())
}

/// Solutions notées par le compte connecté : relire, écrire ou retirer une ligne.
pub(crate) fn solutions(identity: &Value, v: &Value) -> Res<Value> {
    let owner = owner(identity)?;
    if v["op"] == "read" {
        let _held = held();
        let (revision, rows) = load(Book::Solutions, &owner)?;
        return Ok(json!({"revision":revision,"rows":rows}));
    }
    change(&owner, &json!({"book":"solutions","revision":v["revision"],"op":v["op"],"row":v["row"]}), &today())
}

/// Garanties notées à la main par le compte connecté. Rien ne vient du modèle ni du fabricant.
pub(crate) fn warranties(identity: &Value) -> Res<Value> {
    let owner = owner(identity)?;
    let _held = held();
    let (revision, rows) = load(Book::Warranties, &owner)?;
    Ok(json!({"revision":revision,"rows":rows}))
}
/// Fichier montré par l’aperçu. L’import applique ces octets, jamais un fichier relu entre-temps.
struct Shown {
    owner: String,
    revision: Value,
    token: u64,
    bytes: Vec<u8>,
}
static SHOWN: Mutex<Option<Shown>> = Mutex::new(None);
static TOKENS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
fn shown() -> std::sync::MutexGuard<'static, Option<Shown>> {
    SHOWN.lock().unwrap_or_else(|e| e.into_inner())
}
/// Écrire, retirer ou importer. La page ne choisit ni le propriétaire, ni la date, ni le chemin du fichier.
pub(crate) fn warranty(identity: &Value, v: &Value) -> Res<Value> {
    let owner = owner(identity)?;
    match v["op"].as_str() {
        Some("preview") => {
            #[cfg(test)]
            use crate::directory::banc::fichiers::pick;
            #[cfg(not(test))]
            use crate::native::pick;
            *shown() = None;
            let path = pick("warranties")?;
            let mut bytes = vec![];
            std::fs::File::open(&path)
                .and_then(|f| std::io::Read::read_to_end(&mut std::io::Read::take(f, FILE_LIMIT as u64 + 1), &mut bytes))
                .map_err(|_| "Fichier inaccessible. Fermez-le dans Excel, puis recommencez.")?;
            let mut out = import(&owner, &v["revision"], &bytes, false, &today())?;
            out["file"] = json!(path.file_name().and_then(|n| n.to_str()).unwrap_or("Fichier choisi"));
            if out["errorCount"] == 0 && (out["added"] != 0 || out["updated"] != 0) {
                let token = TOKENS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                out["token"] = json!(token);
                *shown() = Some(Shown { owner, revision: v["revision"].clone(), token, bytes });
            }
            Ok(out)
        }
        // L’aperçu ne sert qu’une fois. Un refus oblige à relire le fichier.
        Some("apply") => {
            let kept = shown().take().filter(|k| k.owner == owner && v["token"].as_u64() == Some(k.token));
            let kept = kept.ok_or("Aperçu dépassé. Choisissez de nouveau le fichier. Rien n’a été écrit.")?;
            import(&owner, &kept.revision, &kept.bytes, true, &today())
        }
        _ => change(&owner, &json!({"book":"warranties","revision":v["revision"],"op":v["op"],"row":v["row"]}), &today()),
    }
}

/// Rien de gardé : une liste vide et la révision 0. Un fichier illisible est une erreur, jamais une liste vide.
#[cfg(test)]
fn open(owner: &str) -> Res<Value> {
    let _held = held();
    let shown = |book| load(book, owner).map(|(revision, rows)| json!({"revision":revision,"rows":rows}));
    Ok(json!({"notes":shown(Book::Notes)?,"warranties":shown(Book::Warranties)?}))
}
/// Une seule ligne par demande : `{book, revision, op: "set" | "remove", row}`. Rend le registre relu.
fn change(owner: &str, v: &Value, today: &str) -> Res<Value> {
    let book = Book::read(&v["book"])?;
    let key = book.key(&v["row"])?;
    let _held = held();
    let (revision, mut rows) = load(book, owner)?;
    if v["revision"].as_u64() != Some(revision) {
        return Err(CHANGED.into());
    }
    let at = rows.iter().position(|r| book.key(r).as_ref() == Ok(&key));
    match (v["op"].as_str(), at) {
        (Some("set"), Some(i)) => rows[i] = book.check(&v["row"], Some(&rows[i]), today)?,
        (Some("set"), None) if rows.len() >= book.limit() => return Err(format!("Registre complet : {} lignes au plus.", book.limit())),
        (Some("set"), None) => rows.push(book.check(&v["row"], None, today)?),
        (Some("remove"), Some(i)) => drop(rows.remove(i)),
        (Some("remove"), None) => return Err("Cette ligne n’existe plus. Relisez le carnet.".into()),
        _ => return Err("Demande inconnue.".into()),
    }
    save(book, owner, revision, rows)
}

/// UTF-8, UTF-16 d’Excel ou Windows-1252.
fn decoded(bytes: &[u8]) -> Res<String> {
    if let Some(body) = bytes.strip_prefix(&[0xff, 0xfe]) {
        let units: Vec<_> = body.chunks_exact(2).map(|p| u16::from_le_bytes([p[0], p[1]])).collect();
        return String::from_utf16(&units).map_err(|_| FILE.into());
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return Ok(text.trim_start_matches('\u{feff}').to_owned());
    }
    // Caractères 80 à 9F de Windows-1252. Les autres suivent Latin-1.
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    Ok(bytes.iter().map(|&b| if (0x80..0xa0).contains(&b) { HIGH[usize::from(b) - 0x80] } else { b.into() }).collect())
}
/// Lignes du fichier avec leur numéro. Une cellule entre guillemets peut contenir le séparateur et des retours.
fn table(text: &str, separator: char) -> Res<Vec<(usize, Vec<String>)>> {
    let (mut out, mut row, mut cell) = (vec![], vec![], String::new());
    let (mut quoted, mut closed, mut at, mut start) = (false, false, 1, 1);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\n' {
            at += 1;
        }
        if quoted {
            match c {
                '"' if chars.peek() == Some(&'"') => cell.push(chars.next().unwrap_or('"')),
                '"' => (quoted, closed) = (false, true),
                c => cell.push(c),
            }
        } else if c == '"' && cell.trim().is_empty() && !closed {
            cell.clear();
            quoted = true;
        } else if c == separator || c == '\n' {
            row.push(std::mem::take(&mut cell).trim().to_owned());
            closed = false;
            if c == '\n' {
                out.push((start, std::mem::take(&mut row)));
                start = at;
            }
        } else if c != '\r' {
            if closed && !c.is_whitespace() || c == '"' {
                return Err(format!("Ligne {at} : guillemet inattendu."));
            }
            cell.push(c);
        }
    }
    if quoted {
        return Err(format!("Ligne {start} : guillemet non refermé."));
    }
    if !cell.trim().is_empty() || !row.is_empty() {
        row.push(cell.trim().to_owned());
        out.push((start, row));
    }
    out.retain(|(_, cells)| cells.iter().any(|c| !c.is_empty()));
    Ok(out)
}
const COLUMNS: [(&str, &str, &[&str]); 5] = [
    ("serial", "numéro de série", &["numero de serie", "n° de serie", "no de serie", "num serie", "serie", "serial", "serial number", "serialnumber", "service tag", "sn", "s/n"]),
    ("bought", "date d’achat", &["date d'achat", "date achat", "achat", "achete le", "purchase date", "date"]),
    ("end", "fin de garantie", &["fin de garantie", "fin garantie", "garantie", "fin", "warranty end", "warranty end date", "expiration", "end date"]),
    ("supplier", "fournisseur", &["fournisseur", "supplier", "vendor", "vendeur"]),
    ("note", "note", &["note", "notes", "commentaire", "remarque", "comment"]),
];
fn folded(s: &str) -> String {
    let plain = |c: char| match c {
        'à' | 'â' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' => 'i',
        'ô' | 'ö' => 'o',
        'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        '’' => '\'',
        '_' => ' ',
        c => c,
    };
    s.to_lowercase().chars().map(plain).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}
fn header(cells: &[String]) -> Res<HashMap<&'static str, usize>> {
    let mut out = HashMap::new();
    for (i, cell) in cells.iter().enumerate() {
        let name = folded(cell);
        if let Some((key, title, _)) = COLUMNS.iter().find(|(_, _, names)| names.contains(&name.as_str())) {
            if out.insert(*key, i).is_some() {
                return Err(format!("Deux colonnes pour « {title} ». Gardez-en une seule."));
            }
        }
    }
    if !out.contains_key("serial") || out.len() < 2 {
        return Err("Colonnes attendues : numéro de série, puis date d’achat, fin de garantie, fournisseur ou note.".into());
    }
    Ok(out)
}
/// « 2027-12-31 », « 31/12/2027 », avec ou sans heure. Jamais « 12/31/2027 ».
fn written(raw: &str) -> Res<String> {
    let text = raw.split([' ', 'T']).next().unwrap_or("");
    if text.is_empty() {
        return Ok(String::new());
    }
    let parts: Vec<_> = text.split(['/', '-', '.']).collect();
    let found = match parts[..] {
        [y, m, d] if y.len() == 4 => date(y, m, d),
        [d, m, y] if y.len() == 4 => date(y, m, d),
        _ => None,
    };
    found.ok_or_else(|| format!("date illisible « {raw} »"))
}
/// Garanties d’un fichier CSV. Sans `apply`, seulement le bilan. Une cellule vide garde la valeur connue.
fn import(owner: &str, revision: &Value, bytes: &[u8], apply: bool, today: &str) -> Res<Value> {
    if bytes.is_empty() || bytes.len() > FILE_LIMIT {
        return Err("Fichier vide ou de plus de 5 Mio.".into());
    }
    let text = decoded(bytes)?;
    let first = text.lines().find(|l| !l.trim().is_empty()).ok_or(FILE)?;
    let separator = [';', '\t', ','].into_iter().max_by_key(|s| first.matches(*s).count()).filter(|s| first.contains(*s)).ok_or(FILE)?;
    let lines = table(&text, separator)?;
    let (head, body) = lines.split_first().ok_or(FILE)?;
    let columns = header(&head.1)?;
    let _held = held();
    let (current, mut rows) = load(Book::Warranties, owner)?;
    if revision.as_u64() != Some(current) {
        return Err(CHANGED.into());
    }
    let mut at: HashMap<String, usize> = rows.iter().enumerate().filter_map(|(i, r)| Some((serial(&r["serial"]).ok()?, i))).collect();
    let mut taken: HashMap<String, usize> = HashMap::new();
    let (mut added, mut updated, mut same, mut errors, mut sample) = (0, 0, 0, vec![], vec![]);
    for (number, cells) in body {
        let cell = |key: &str| columns.get(key).and_then(|&i| cells.get(i)).map_or("", String::as_str);
        let result = (|| {
            let key = serial(&json!(cell("serial")))?;
            if let Some(first) = taken.insert(key.clone(), *number) {
                return Err(format!("numéro déjà présent ligne {first}"));
            }
            let old = at.get(&key).map(|&i| rows[i].clone());
            let keep = |key: &str, new: String| if new.is_empty() { old.as_ref().map_or(json!(""), |o| o[key].clone()) } else { json!(new) };
            let row = json!({"serial":key,"bought":keep("bought", written(cell("bought"))?),"end":keep("end", written(cell("end"))?),
                "supplier":keep("supplier", cell("supplier").into()),"note":keep("note", cell("note").split_whitespace().collect::<Vec<_>>().join(" ")),"uuid":keep("uuid", String::new())});
            Ok((key, Book::Warranties.check(&row, old.as_ref(), today)?, old))
        })();
        match result {
            Err(message) => errors.push(json!({"line":number,"message":message})),
            Ok((key, mut row, old)) => {
                if let Some(old) = &old {
                    let fresh = std::mem::replace(&mut row["updated"], old["updated"].clone());
                    if &row == old {
                        same += 1;
                        continue;
                    }
                    row["updated"] = fresh;
                }
                if sample.len() < 200 {
                    sample.push(row.clone());
                }
                match at.get(&key) {
                    Some(&i) => {
                        rows[i] = row;
                        updated += 1;
                    }
                    None => {
                        at.insert(key, rows.len());
                        rows.push(row);
                        added += 1;
                    }
                }
            }
        }
    }
    if rows.len() > Book::Warranties.limit() {
        return Err(format!("Registre complet : {} lignes au plus. Rien n’a été écrit.", Book::Warranties.limit()));
    }
    let count = errors.len();
    errors.truncate(20);
    let mut out = json!({"added":added,"updated":updated,"same":same,"errorCount":count,"errors":errors,"sample":sample,"applied":false});
    if apply {
        if count > 0 {
            return Err(format!("{count} ligne(s) à corriger dans le fichier. Rien n’a été écrit."));
        }
        if added + updated > 0 {
            out["warranties"] = save(Book::Warranties, owner, current, rows)?;
        }
        out["applied"] = json!(true);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    const DAY: &str = "2026-12-31";
    const ID: &str = "4C4C4544-0042-3010-8051-B4C04F4A3132";
    fn note(over: Value) -> Value {
        let mut row = json!({"kind":"host","id":ID,"name":"PC-01","label":"","text":"Écran à changer","reminder":""});
        row.as_object_mut().unwrap().extend(over.as_object().unwrap().clone());
        row
    }
    fn set(owner: &str, book: &str, revision: u64, row: Value) -> Res<Value> {
        change(owner, &json!({"book":book,"revision":revision,"op":"set","row":row}), DAY)
    }

    #[test]
    fn une_note_s_ajoute_se_remplace_et_se_retire() {
        assert_eq!(open("a").unwrap(), json!({"notes":{"revision":0,"rows":[]},"warranties":{"revision":0,"rows":[]}}));
        let one = set("a", "notes", 0, note(json!({"text":" Ligne 1\r\nLigne 2 "}))).unwrap();
        assert_eq!(one, json!({"revision":1,"rows":[{"kind":"host","id":ID,"name":"PC-01","label":"","text":"Ligne 1\nLigne 2","reminder":"","created":DAY,"updated":DAY}]}));
        assert_eq!(open("a").unwrap()["notes"], one);
        // Même fiche écrite avec une autre casse : la note est remplacée, sa date de création reste.
        let two = change("a", &json!({"book":"notes","revision":1,"op":"set","row":note(json!({"id":ID.to_lowercase(),"label":"pret","reminder":"2027-01-05"}))}), "2027-01-02").unwrap();
        assert_eq!((two["rows"].as_array().unwrap().len(), &two["rows"][0]["created"], &two["rows"][0]["updated"], &two["rows"][0]["label"]), (1, &json!(DAY), &json!("2027-01-02"), &json!("pret")));
        // Un compte et un ordinateur peuvent porter le même identifiant.
        assert_eq!(set("a", "notes", 2, note(json!({"kind":"user"}))).unwrap()["rows"].as_array().unwrap().len(), 2);
        let gone = change("a", &json!({"book":"notes","revision":3,"op":"remove","row":{"kind":"host","id":ID}}), DAY).unwrap();
        assert_eq!((gone["revision"].clone(), gone["rows"][0]["kind"].clone(), gone["rows"].as_array().unwrap().len()), (json!(4), json!("user"), 1));
        assert_eq!(open("autre").unwrap()["notes"]["revision"], 0);
    }
    #[test]
    fn chaque_compte_a_son_carnet() {
        let who = |server: &str, user: &str| json!({"server":server,"user":user});
        let (one, two) = (who("https://wapt.exemple.invalid", "premier"), who("https://wapt.exemple.invalid", "second"));
        let asked = json!({"action":"Notes","book":"warranties","op":"set","revision":0,"row":note(json!({}))});
        let kept = super::note(&one, &asked).unwrap();
        // Le registre et la date viennent d’ici, pas de la page.
        assert_eq!((kept["revision"].clone(), kept["rows"][0]["created"].clone()), (json!(1), json!(today())));
        assert_eq!(notes(&one).unwrap(), kept);
        assert_eq!(open("https://wapt.exemple.invalid\npremier").unwrap()["warranties"]["revision"], 0);
        for other in [two, who("https://autre.exemple.invalid", "premier")] {
            assert_eq!(notes(&other).unwrap(), json!({"revision":0,"rows":[]}));
        }
        for nobody in [who("", "premier"), who("https://wapt.exemple.invalid", ""), json!({}), json!(null)] {
            assert!(notes(&nobody).unwrap_err().contains("Connectez-vous"));
            assert!(super::note(&nobody, &asked).unwrap_err().contains("Connectez-vous"));
        }
    }
    #[test]
    fn une_revision_perimee_n_ecrit_rien() {
        set("r", "notes", 0, note(json!({}))).unwrap();
        for stale in [json!(0), json!(2), json!("1"), json!(null)] {
            for op in ["set", "remove"] {
                assert_eq!(change("r", &json!({"book":"notes","revision":stale,"op":op,"row":note(json!({"text":"x"}))}), DAY).unwrap_err(), CHANGED);
            }
        }
        assert_eq!(open("r").unwrap()["notes"]["rows"][0]["text"], "Écran à changer");
        assert!(change("r", &json!({"book":"notes","revision":1,"op":"remove","row":{"kind":"user","id":ID}}), DAY).unwrap_err().contains("n’existe plus"));
        assert!(change("r", &json!({"book":"notes","revision":1,"op":"vider","row":note(json!({}))}), DAY).is_err());
        assert!(change("r", &json!({"book":"autre","revision":1,"op":"set","row":note(json!({}))}), DAY).is_err());
        assert_eq!(open("r").unwrap()["notes"]["revision"], 1);
    }
    #[test]
    fn chaque_valeur_douteuse_est_refusee() {
        for bad in [
            json!({"kind":"groupe"}), json!({"id":""}), json!({"id":"court"}), json!({"id":"../../fichier"}), json!({"id":7}), json!({"label":"perdu"}), json!({"text":"x".repeat(2001)}), json!({"text":"a\u{202e}b"}), json!({"text":"a\u{7}b"}), json!({"text":7}),
            json!({"name":"a\nb"}), json!({"name":"x".repeat(257)}), json!({"reminder":"2026-02-30"}), json!({"reminder":"31/12/2026"}), json!({"reminder":"2026-13-01"}), json!({"reminder":"1899-01-01"}), json!({"text":" "}),
        ] {
            assert!(set("v", "notes", 0, note(bad.clone())).is_err(), "{bad}");
        }
        for good in [json!({"text":"x".repeat(2000)}), json!({"text":"","label":"stock"}), json!({"text":"","reminder":"2028-02-29"})] {
            let revision = open("v").unwrap()["notes"]["revision"].as_u64().unwrap();
            assert!(set("v", "notes", revision, note(good.clone())).is_ok(), "{good}");
        }
        for bad in [
            json!({"serial":"AB1","end":"2027-01-01"}), json!({"serial":"To be filled by O.E.M.","end":"2027-01-01"}), json!({"serial":"00000000","end":"2027-01-01"}), json!({"serial":"ABCDÉ","end":"2027-01-01"}), json!({"serial":"AB12"}),
            json!({"serial":"AB12","bought":"2027-01-02","end":"2027-01-01"}), json!({"serial":"AB12","end":"demain"}),
        ] {
            assert!(set("v", "warranties", 0, bad.clone()).is_err(), "{bad}");
        }
        let kept = set("v", "warranties", 0, json!({"serial":" ab 12 ","bought":"2024-01-31","end":"2027-01-31","uuid":ID})).unwrap();
        assert_eq!(kept["rows"][0], json!({"serial":"AB12","bought":"2024-01-31","end":"2027-01-31","supplier":"","note":"","uuid":ID,"created":DAY,"updated":DAY}));
    }
    #[test]
    fn un_carnet_abime_n_est_pas_un_carnet_vide() {
        let coffre = Coffre::profile().unwrap();
        for bad in [json!([]), json!({"rows":[]}), json!({"revision":1}), json!({"revision":"1","rows":[]}), json!({"revision":1,"rows":{}})] {
            coffre.write(Usage::Carnet, "abîmé", &bad).unwrap();
            assert_eq!(open("abîmé").unwrap_err(), DAMAGED);
            assert_eq!(set("abîmé", "notes", 1, note(json!({}))).unwrap_err(), DAMAGED);
        }
    }
    fn windows(text: &str) -> Vec<u8> {
        text.chars().map(|c| if c == '’' { 0x92 } else { u8::try_from(u32::from(c)).unwrap() }).collect()
    }
    #[test]
    fn un_csv_windows_se_lit_avant_de_s_appliquer() {
        let csv = "Numéro de série;Date d’achat;Fin de garantie;Fournisseur;Note\r\nab 12;31/01/2024;2027-01-31 00:00:00;\"Société \"\"Été\"\"; Lyon\";\"Deux\r\nlignes\"\r\n\r\nCD34;;01.02.2028;;\r\n";
        let read = |apply, revision: u64| import("i", &json!(revision), &windows(csv), apply, DAY).unwrap();
        let dry = read(false, 0);
        assert_eq!((dry["added"].clone(), dry["errorCount"].clone(), dry["applied"].clone(), open("i").unwrap()["warranties"]["revision"].clone()), (json!(2), json!(0), json!(false), json!(0)));
        assert_eq!(dry["sample"][0], json!({"serial":"AB12","bought":"2024-01-31","end":"2027-01-31","supplier":"Société \"Été\"; Lyon","note":"Deux lignes","uuid":"","created":DAY,"updated":DAY}));
        let done = read(true, 0);
        assert_eq!((done["applied"].clone(), done["warranties"]["revision"].clone(), open("i").unwrap()["warranties"].clone()), (json!(true), json!(1), done["warranties"].clone()));
        // Relire le même fichier ne change rien, pas même la révision.
        let again = read(true, 1);
        assert_eq!((again["same"].clone(), again["added"].clone(), again["updated"].clone(), again.get("warranties")), (json!(2), json!(0), json!(0), None));
        // Une cellule vide garde ce qui était connu.
        let more = import("i", &json!(1), "serial,supplier,end\nCD34,Atelier,\n".as_bytes(), true, "2027-01-01").unwrap();
        assert_eq!((&more["updated"], &more["warranties"]["rows"][1]["end"], &more["warranties"]["rows"][1]["supplier"], &more["warranties"]["rows"][1]["created"]), (&json!(1), &json!("2028-02-01"), &json!("Atelier"), &json!(DAY)));
        assert_eq!(import("i", &json!(1), csv.as_bytes(), true, DAY).unwrap_err(), CHANGED);
    }
    #[test]
    fn un_fichier_faux_dit_ses_lignes_et_n_ecrit_rien() {
        let csv = "sn\tfin\nAB12\t2027-01-31\nab12\t2028-01-31\nCD34\t12/31/2027\n\t2027-01-31\nEF56\t\n\"GH\n78\"\t2027-02-30\n";
        let out = import("f", &json!(0), csv.as_bytes(), false, DAY).unwrap();
        assert_eq!((out["added"].clone(), out["errorCount"].clone()), (json!(1), json!(5)));
        assert_eq!(out["errors"].as_array().unwrap().iter().map(|e| e["line"].as_u64().unwrap()).collect::<Vec<_>>(), [3, 4, 5, 6, 7]);
        assert_eq!(out["errors"][0]["message"], "numéro déjà présent ligne 2");
        assert!(import("f", &json!(0), csv.as_bytes(), true, DAY).unwrap_err().contains("5 ligne(s)"));
        assert_eq!(open("f").unwrap()["warranties"]["revision"], 0);
        for bad in ["", "\n\n", "serial\nAB12", "serial;serie;fin\nAB12;x;", "poste;fin\nPC;2027-01-01", "serial;fin\n\"AB12;2027-01-01", "serial;fin\nAB\"12;2027-01-01", "serial;fin\n\"AB12\"x;2027-01-01"] {
            assert!(import("f", &json!(0), bad.as_bytes(), false, DAY).is_err(), "{bad}");
        }
        assert!(import("f", &json!(0), &vec![b'a'; 5 * 1024 * 1024 + 1], false, DAY).is_err());
        let utf16: Vec<u8> = [0xff, 0xfe].into_iter().chain("Série;Fin\nAB12;2027-01-31".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert_eq!(import("f", &json!(0), &utf16, false, DAY).unwrap()["added"], 1);
        assert_eq!(import("f", &json!(0), "\u{feff}Série;Fin\nAB12;2027-01-31".as_bytes(), false, DAY).unwrap()["added"], 1);
    }
    #[test]
    fn l_import_applique_ce_que_l_apercu_a_montre() {
        let who = |user: &str| json!({"server":"https://wapt.exemple.invalid","user":user});
        let (one, two) = (who("garanties-1"), who("garanties-2"));
        let dir = std::env::temp_dir().join(format!("waptext-garanties-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("garanties.csv");
        let preview = |who: &Value, revision: u64, text: &str| {
            std::fs::write(&file, text).unwrap();
            crate::directory::banc::fichiers::choisir(Some(file.clone()));
            warranty(who, &json!({"op":"preview","revision":revision})).unwrap()
        };
        let apply = |who: &Value, token: &Value| warranty(who, &json!({"op":"apply","token":token}));
        // Annuler le sélecteur n’écrit rien.
        assert_eq!(warranty(&one, &json!({"op":"preview","revision":0})).unwrap_err(), "Sélection annulée.");
        let seen = preview(&one, 0, "série;fin\nSN-01;2030-01-31\n");
        assert_eq!((&seen["added"], &seen["file"], &seen["applied"]), (&json!(1), &json!("garanties.csv"), &json!(false)));
        assert_eq!(warranties(&one).unwrap()["rows"], json!([]));
        // Un autre compte ne reçoit pas cet aperçu, même à la même révision.
        assert!(apply(&two, &seen["token"]).unwrap_err().contains("Aperçu dépassé"));
        assert_eq!(warranties(&two).unwrap(), json!({"revision":0,"rows":[]}));
        let seen = preview(&one, 0, "série;fin\nSN-01;2030-01-31\n");
        // Le fichier change après l’aperçu : ce qui a été montré s’applique, une seule fois et pour ce compte.
        std::fs::write(&file, "série;fin\nSN-02;2031-01-31\n").unwrap();
        for wrong in [json!(null), json!(0), json!(seen["token"].as_u64().unwrap() + 1)] {
            assert!(apply(&one, &wrong).unwrap_err().contains("Aperçu dépassé"));
        }
        assert!(apply(&one, &seen["token"]).is_err(), "Une demande fausse périme l’aperçu");
        let seen = preview(&one, 0, "série;fin\nSN-01;2030-01-31\n");
        std::fs::write(&file, "série;fin\nSN-02;2031-01-31\n").unwrap();
        let done = apply(&one, &seen["token"]).unwrap();
        assert_eq!((&done["applied"], &done["warranties"]["rows"][0]["serial"]), (&json!(true), &json!("SN-01")));
        assert_eq!(warranties(&one).unwrap(), done["warranties"]);
        assert!(apply(&one, &seen["token"]).is_err());
        // Une garantie écrite entre l’aperçu et l’import le périme. Un fichier faux ne donne aucun jeton.
        let seen = preview(&one, 1, "série;fin\nSN-03;2030-01-31\n");
        warranty(&one, &json!({"op":"remove","revision":1,"row":{"serial":"sn-01"}})).unwrap();
        assert_eq!(apply(&one, &seen["token"]).unwrap_err(), CHANGED);
        assert!(preview(&one, 2, "série;fin\nSN-03;demain\n").get("token").is_none());
        assert_eq!(warranties(&one).unwrap(), json!({"revision":2,"rows":[]}));
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn vingt_mille_garanties_au_plus() {
        let csv = |n: usize| std::iter::once("serial;fin".to_owned()).chain((0..n).map(|i| format!("SN-{i:06};2027-01-31"))).collect::<Vec<_>>().join("\n");
        let shown = import("g", &json!(0), csv(20_000).as_bytes(), false, DAY).unwrap();
        assert_eq!((&shown["added"], shown["sample"].as_array().unwrap().len()), (&json!(20_000), 200));
        assert!(import("g", &json!(0), csv(20_001).as_bytes(), false, DAY).unwrap_err().contains("20000 lignes"));
    }
    #[test]
    fn une_solution_par_paquet_et_par_cause() {
        let book = Book::Solutions;
        let row = json!({"package":"Demo-Agenda","cause":"busy","text":" Relancer après le redémarrage.\r\nSinon réparer. ","autre":"NON"});
        assert_eq!(book.key(&row).unwrap(), "demo-agenda\nbusy");
        assert_eq!(book.check(&row, Some(&json!({"created":"2026-01-02"})), "2026-01-03").unwrap(),
            json!({"package":"Demo-Agenda","cause":"busy","text":"Relancer après le redémarrage.\nSinon réparer.","created":"2026-01-02","updated":"2026-01-03"}));
        for (key, value) in [("package", "a b"), ("package", ""), ("cause", "x"), ("cause", "busy/../x")] {
            let mut bad = row.clone();
            bad[key] = json!(value);
            assert!(book.key(&bad).is_err(), "{key} {value}");
        }
        for text in [" ".to_owned(), "x".repeat(1_001), "a\u{202e}b".into()] {
            let mut bad = row.clone();
            bad["text"] = json!(text);
            assert!(book.check(&bad, None, "2026-01-03").is_err());
        }
    }
}
