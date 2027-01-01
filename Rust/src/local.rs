//! Données locales de ce profil Windows : les compter par catégorie, puis en effacer une seule.
//! L’aperçu rend l’empreinte de ce qu’il a compté. L’effacement la relit sous le même verrou
//! et s’arrête si elle a changé. Aucun contenu, aucun nom ne part vers la page.
use crate::{
    admin::{direct, receipts},
    coffre::{Coffre, Usage, UNREADABLE},
    directory, ops,
    prefs::{self, sealed, Change, Sealed, Stored},
    queries::grouped,
    string,
    studio::book,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use ring::digest::{digest, SHA256};
use serde_json::{json, Value};
use std::time::{Duration, SystemTime};

type Res<T> = Result<T, String>;
const CHANGED: &str = "Ces données ont changé depuis l’aperçu. Rien n’a été effacé. Recommencez.";
const NOTHING: &str = "Il n’y a rien à effacer dans cette catégorie.";

/// Ce qu’un registre local contient pour une catégorie.
#[derive(Default, Debug, PartialEq, Eq)]
pub(crate) struct Stock {
    /// Éléments qui peuvent partir.
    pub count: usize,
    /// Éléments dont une reprise dépend. Ils restent.
    pub held: usize,
    /// Le plus récent, en secondes.
    pub last: Option<u64>,
    /// Texte du registre une fois la catégorie effacée.
    pub rest: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Part {
    Kept(Usage),
    Sends,
    Campaign,
    Journal,
    Actions,
    Snapshots,
    Generator,
}
/// Un registre de plus oblige à dire ici quelles catégories il contient.
fn parts(which: Sealed) -> &'static [Part] {
    match which {
        Sealed::Sends => &[Part::Sends],
        Sealed::Campaign => &[Part::Campaign],
        Sealed::Interventions => &[Part::Journal],
        Sealed::Directory => &[Part::Actions, Part::Snapshots],
        Sealed::Generator => &[Part::Generator],
    }
}
impl Part {
    fn named(name: &str) -> Res<(Self, Option<Sealed>)> {
        if let Some(usage) = Usage::ALL.into_iter().find(|u| u.name() == name) {
            return Ok((Self::Kept(usage), None));
        }
        let stores = Sealed::ALL.into_iter().flat_map(|w| parts(w).iter().map(move |p| (*p, Some(w))));
        stores.into_iter().find(|(p, _)| p.name() == name).ok_or_else(|| "Catégorie inconnue.".into())
    }
    fn name(self) -> &'static str {
        match self {
            Self::Kept(usage) => usage.name(),
            Self::Sends => "envois",
            Self::Campaign => "recusCampagnes",
            Self::Journal => "interventions",
            Self::Actions => "actions",
            Self::Snapshots => "copies",
            Self::Generator => "generateur",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Kept(usage) => usage.label(),
            Self::Sends => "Reçus des envois directs",
            Self::Campaign => "Reçus des campagnes",
            Self::Journal => "Journal des interventions",
            Self::Actions => "Reçus des modifications d’annuaire",
            Self::Snapshots => "Relevés d’annuaire gardés",
            Self::Generator => "Profil du générateur de mots de passe",
        }
    }
    /// Un élément, plusieurs éléments.
    fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Kept(Usage::Carnet) => ("note", "notes"),
            Self::Kept(Usage::Garanties) => ("garantie", "garanties"),
            Self::Kept(Usage::Console) => ("commande", "commandes"),
            Self::Kept(Usage::Parc | Usage::Veille | Usage::Resumes | Usage::Reprise
                | Usage::Retours | Usage::Inverses | Usage::Solutions | Usage::Campagnes | Usage::Tableaux) => ("fichier", "fichiers"),
            Self::Sends | Self::Campaign | Self::Actions => ("reçu", "reçus"),
            Self::Journal => ("ligne", "lignes"),
            Self::Snapshots => ("relevé", "relevés"),
            Self::Generator => ("profil", "profils"),
        }
    }
    fn say(self, n: usize) -> String {
        let (one, many) = self.words();
        format!("{}\u{a0}{}", grouped(n), if n < 2 { one } else { many })
    }
    fn stock(self, text: &str) -> Option<Stock> {
        match self {
            Self::Kept(_) => None,
            Self::Sends => direct::stock(text),
            Self::Campaign => receipts::stock(text),
            Self::Journal => book::journal::stock(text),
            Self::Actions => directory::journal::stock(text, true),
            Self::Snapshots => directory::journal::stock(text, false),
            Self::Generator => Some(Stock { count: 1, ..Stock::default() }),
        }
    }
    /// Ce que l’effacement change, au-delà du nombre.
    fn effect(self) -> Option<&'static str> {
        match self {
            Self::Kept(Usage::Console) => Some("La console ne garde plus ses commandes tant que vous ne le demandez pas de nouveau."),
            Self::Kept(Usage::Carnet) => Some("Les notes, étiquettes et rappels disparaissent des fiches, pour tous les comptes WAPT de cette session Windows."),
            Self::Kept(Usage::Garanties) => Some("Les dates d’achat et de garantie saisies ou importées disparaissent des fiches."),
            Self::Actions => Some("L’annulation d’une création d’unité récente ne sera plus proposée."),
            Self::Snapshots => Some("Ces relevés ne pourront plus servir de comparaison ni de restauration."),
            Self::Generator => Some("Les mots de passe proposés reprennent 24 caractères avec symboles."),
            _ => None,
        }
    }
    fn stays(self) -> Option<&'static str> {
        match self {
            Self::Kept(Usage::Parc) => Some("Le relevé affiché reste à l’écran et la durée choisie reste."),
            Self::Journal => Some("La durée de conservation choisie reste."),
            _ => None,
        }
    }
}

/// Contenu d’un registre. Illisible et absent sont deux réponses.
enum Look {
    Empty,
    Unreadable,
    Read(Stock),
}
fn look(part: Part, stored: &Stored) -> Look {
    match stored {
        Stored::Empty => Look::Empty,
        Stored::Unreadable => Look::Unreadable,
        Stored::Text(text) => part.stock(text).map_or(Look::Unreadable, Look::Read),
    }
}
fn print(text: &str) -> String {
    URL_SAFE_NO_PAD.encode(&digest(&SHA256, text.as_bytes()).as_ref()[..18])
}
fn seal(stored: &Stored) -> String {
    match stored {
        Stored::Empty => "vide".into(),
        Stored::Unreadable => "illisible".into(),
        Stored::Text(text) => print(text),
    }
}
/// Un registre illisible arrête les envois : il doit pouvoir partir, sauf par la catégorie
/// voisine du même fichier, qui emporterait des reçus sans le dire.
fn lost(part: Part) -> Option<&'static str> {
    match part {
        Part::Sends | Part::Campaign => Some("Des envois sans résultat connu y figurent peut-être. Contrôlez d’abord les dernières demandes dans WAPT."),
        Part::Actions => Some("Les relevés d’annuaire du même registre partent aussi. Contrôlez d’abord les dernières modifications dans l’annuaire."),
        Part::Snapshots => None,
        Part::Journal | Part::Generator | Part::Kept(_) => Some("Son contenu est déjà perdu."),
    }
}
const SHARED: &str = "Ces relevés partagent leur registre avec les reçus d’annuaire. Effacez la ligne des reçus pour repartir.";
const HELD: &str = "Chaque reçu empêche un second envoi. Il part une fois l’état relu dans WAPT, ou après sept jours.";
fn waiting(part: Part, n: usize) -> String {
    let (word, what) = (part.say(n), if n < 2 { "reste : son résultat n’est pas confirmé" } else { "restent : leur résultat n’est pas confirmé" });
    format!("{word} {what} et une reprise en dépend.")
}

/// Une ligne par catégorie tenue dans le registre Windows, même vide.
pub(crate) fn stores() -> Vec<Value> {
    let mut rows = vec![];
    for which in Sealed::ALL {
        for part in parts(which) {
            let mut row = json!({"usage":part.name(),"label":part.label()});
            let seen = sealed(which, |stored| {
                let bytes = if let Stored::Text(t) = &stored { Some(t.len()) } else { None };
                Ok((Change::Keep, (look(*part, &stored), bytes)))
            });
            match seen {
                Ok((Look::Empty, _)) => row["count"] = json!(0),
                Ok((Look::Read(s), bytes)) => {
                    row["count"] = json!(s.count + s.held);
                    row["detail"] = json!(part.say(s.count + s.held));
                    if s.count + s.held > 0 {
                        // Deux catégories d’un même registre n’ont pas chacune leur taille.
                        row["bytes"] = if parts(which).len() == 1 { json!(bytes) } else { Value::Null };
                        let last = s.last.map(|t| SystemTime::UNIX_EPOCH + Duration::from_secs(t));
                        row["written"] = json!(last.map(|t| ops::stamp(t.into())));
                    }
                    if s.held > 0 {
                        row["held"] = json!(waiting(*part, s.held));
                    }
                    row["erase"] = json!(s.count > 0);
                    if s.count == 0 && s.held > 0 {
                        row["why"] = json!(if *part == Part::Campaign { HELD.into() } else { waiting(*part, s.held) });
                    }
                }
                Ok((Look::Unreadable, _)) => {
                    row["problem"] = json!("Illisible");
                    row["erase"] = json!(lost(*part).is_some());
                    if lost(*part).is_none() {
                        row["why"] = json!(SHARED);
                    }
                }
                Err(_) => {
                    row["problem"] = json!("Inaccessible");
                    row["erase"] = json!(false);
                    row["why"] = json!("Le profil Windows refuse la lecture. Fermez les autres fenêtres WAPTEXT puis recommencez.");
                }
            }
            rows.push(row);
        }
    }
    rows
}
/// Nombre d’éléments d’un fichier gardé, quand le nombre de fichiers ne dit rien.
fn inside(coffre: &Coffre, usage: Usage) -> Res<(usize, bool)> {
    let (mut n, mut unreadable) = (0, false);
    for value in coffre.contents(usage)? {
        let list = value.as_ref().map(|v| if usage == Usage::Console { v } else { &v["rows"] });
        match list.and_then(Value::as_array) {
            Some(rows) => n += rows.len(),
            None => unreadable = true,
        }
    }
    Ok((n, unreadable))
}
fn counted(usage: Usage) -> bool {
    matches!(usage, Usage::Carnet | Usage::Garanties | Usage::Console)
}
/// Complète la ligne d’un usage du coffre.
pub(crate) fn detail(coffre: &Coffre, row: &mut Value) {
    row["erase"] = json!(true);
    let Some(usage) = Usage::ALL.into_iter().find(|u| u.name() == string(&row["usage"]) && counted(*u)) else {
        return;
    };
    match inside(coffre, usage) {
        Ok((n, false)) => row["detail"] = json!(Part::Kept(usage).say(n)),
        _ => row["problem"] = json!("Illisible"),
    }
}

/// Ce qui partira, ce qui restera, et l’empreinte à rendre pour effacer.
pub(crate) fn preview(name: &str) -> Res<Value> {
    let (part, store) = Part::named(name)?;
    let (mark, mut effects, mut untouched) = match store {
        None => prefs::keeping(|| {
            let (Part::Kept(usage), coffre) = (part, Coffre::profile()?) else {
                return Err(UNREADABLE.into());
            };
            let files = coffre.entries()?.iter().filter(|e| e.usage == usage).count();
            if files == 0 {
                return Err(NOTHING.into());
            }
            let files = format!("{}\u{a0}{}", grouped(files), if files < 2 { "fichier" } else { "fichiers" });
            let what = match counted(usage).then(|| inside(&coffre, usage)).transpose()? {
                Some((_, true)) => format!("{files}, dont une partie illisible"),
                Some((n, false)) => format!("{}, dans {files}", part.say(n)),
                None => files,
            };
            Ok((print(&coffre.listing(usage)?), vec![format!("Effacer « {} » : {what}.", part.label())], vec![]))
        })?,
        Some(which) => sealed(which, |stored| {
            let (effects, untouched) = match look(part, &stored) {
                Look::Empty => return Err(NOTHING.into()),
                Look::Unreadable => {
                    let why = lost(part).ok_or(SHARED)?;
                    (vec![format!("Effacer « {} », devenu illisible.", part.label()), why.into()], vec![])
                }
                Look::Read(s) if s.count == 0 => {
                    return Err(if s.held > 0 { waiting(part, s.held) } else { NOTHING.into() })
                }
                Look::Read(s) => (
                    vec![format!("Effacer « {} » : {}.", part.label(), part.say(s.count))],
                    if s.held > 0 { vec![waiting(part, s.held)] } else { vec![] },
                ),
            };
            Ok((Change::Keep, (seal(&stored), effects, untouched)))
        })?,
    };
    effects.extend(part.effect().map(str::to_owned));
    untouched.extend(part.stays().map(str::to_owned));
    untouched.push("Les autres catégories de la liste restent.".into());
    untouched.push("WAPT et l’annuaire ne changent pas.".into());
    Ok(json!({"part":part.name(),"label":part.label(),"seal":mark,"effects":effects,"untouched":untouched}))
}
/// Effacer une catégorie déjà montrée, puis rendre la liste relue.
pub(crate) fn clear(name: &str, expected: &str) -> Res<Value> {
    let (part, store) = Part::named(name)?;
    let stale = |mark: String| if mark == expected { Ok(()) } else { Err(CHANGED.to_owned()) };
    match store {
        None => prefs::keeping(|| {
            let Part::Kept(usage) = part else {
                return Err(CHANGED.into());
            };
            let coffre = Coffre::profile()?;
            stale(print(&coffre.listing(usage)?))?;
            coffre.erase_all(&[usage]).map(drop)
        })?,
        Some(which) => sealed(which, |stored| {
            stale(seal(&stored))?;
            let change = match look(part, &stored) {
                Look::Unreadable if lost(part).is_some() => Change::Erase,
                Look::Read(s) if s.count > 0 && s.rest.is_empty() => Change::Erase,
                Look::Read(s) if s.count > 0 => Change::Write(s.rest),
                _ => return Err(NOTHING.into()),
            };
            Ok((change, ()))
        })?,
    }
    let mut state = crate::releves::etat()?;
    state["cleared"] = json!(part.label());
    Ok(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prefs::memory::{self, Refusal};

    fn now() -> u64 {
        crate::clock::utc().unix_timestamp() as u64
    }
    fn sent(t: u64, r: u64) -> Value {
        json!({"t":t * 1_000_000_000,"r":r * 1_000_000_000,"mute":false,"owner":"A".repeat(12),"op":"install",
            "package":"demo-outil","total":1,"sent":"B".repeat(12),"next":"","done":true})
    }
    fn record(token: &str, kind: &str, state: &str) -> Value {
        json!({"owner":"a","time":now() as i64,"token":token,"type":kind,"state":state,"name":"PC-SECRET"})
    }
    /// Un profil fictif avec une ligne au moins dans chaque registre et trois fichiers gardés.
    fn profile() -> Coffre {
        let put = |which, v: Value| memory::put(which, Some(Some(&v.to_string())));
        put(Sealed::Sends, json!([sent(now() - 60, 0), sent(now() - 50, now() - 40), sent(now() - 30, now() - 20)]));
        put(Sealed::Campaign, json!({"marque": now() * 1_000_000_000}));
        put(Sealed::Interventions, json!({"days":90,"lines":[[now() * 1_000_000, "Restart", 1, "c", null, null]]}));
        put(Sealed::Directory, json!([record("un", "action", "verified"), record("deux", "action", "pending"), record("trois", "card", "")]));
        put(Sealed::Generator, json!([32, false]));
        let coffre = Coffre::profile().unwrap();
        coffre.write(Usage::Console, "serveur\npilote", &json!(["help", "hosts"])).unwrap();
        coffre.write(Usage::Carnet, "serveur\npilote", &json!({"revision":1,"rows":[{"name":"PC-SECRET"}]})).unwrap();
        coffre.write(Usage::Reprise, "", &json!({"page":"Postes"})).unwrap();
        coffre
    }
    fn texts() -> Vec<Option<Option<String>>> {
        Sealed::ALL.into_iter().map(memory::text).collect()
    }
    fn files(coffre: &Coffre) -> Vec<Usage> {
        coffre.entries().unwrap().into_iter().map(|e| e.usage).collect()
    }
    fn wipe(name: &str) -> Res<Value> {
        let seen = preview(name)?;
        clear(name, string(&seen["seal"]))
    }

    #[test]
    fn chaque_categorie_a_un_nom_un_nombre_et_aucun_contenu() {
        profile();
        let mut names = vec![];
        for part in Usage::ALL.into_iter().map(Part::Kept).chain(Sealed::ALL.into_iter().flat_map(|w| parts(w).to_vec())) {
            assert!(!part.label().is_empty() && !names.contains(&part.name()), "{part:?}");
            assert_eq!(Part::named(part.name()).unwrap().0, part);
            names.push(part.name());
        }
        let state = crate::releves::etat().unwrap();
        let text = state.to_string();
        for private in ["PC-SECRET", "demo-outil", "marque", "pilote", "hosts\""] {
            assert!(private == "hosts\"" || !text.contains(private), "{private}");
        }
        let row = |name: &str| {
            let all = state["entries"].as_array().unwrap().iter().chain(state["stores"].as_array().unwrap());
            all.into_iter().find(|r| r["usage"] == name).unwrap().clone()
        };
        assert_eq!(row("envois")["detail"], "3\u{a0}reçus");
        assert!(row("envois")["held"].as_str().unwrap().starts_with("1\u{a0}reçu reste"));
        assert_eq!((&row("recusCampagnes")["erase"], &row("recusCampagnes")["why"]), (&json!(false), &json!(HELD)));
        assert_eq!(row("actions")["count"], 2);
        assert_eq!(row("copies")["count"], 1);
        assert_eq!(row("interventions")["detail"], "1\u{a0}ligne");
        assert_eq!(row("console")["detail"], "2\u{a0}commandes");
        assert_eq!(row("carnet")["detail"], "1\u{a0}note");
        assert_eq!(row("generateur")["detail"], "1\u{a0}profil");
    }
    #[test]
    fn effacer_une_categorie_laisse_toutes_les_autres() {
        for (name, index) in [("envois", 0), ("interventions", 1), ("actions", 3), ("copies", 3), ("generateur", 4)] {
            let coffre = profile();
            let (before, kept) = (texts(), files(&coffre));
            let seen = preview(name).unwrap();
            assert_eq!(texts(), before, "l’aperçu n’écrit rien");
            clear(name, string(&seen["seal"])).unwrap();
            for (i, (a, b)) in before.iter().zip(texts()).enumerate() {
                assert_eq!(*a == b, i != index, "{name} {i}");
            }
            assert_eq!(files(&coffre), kept, "{name}");
        }
        for usage in [Usage::Console, Usage::Carnet, Usage::Reprise] {
            let coffre = profile();
            let before = texts();
            wipe(usage.name()).unwrap();
            assert_eq!(texts(), before);
            let left = files(&coffre);
            assert!(left.len() == 2 && !left.contains(&usage));
        }
    }
    #[test]
    fn un_recu_utile_a_une_reprise_ne_part_jamais() {
        profile();
        wipe("envois").unwrap();
        let left: Value = serde_json::from_str(&memory::text(Sealed::Sends).unwrap().unwrap()).unwrap();
        assert_eq!(left, json!([sent(left[0]["t"].as_u64().unwrap() / 1_000_000_000, 0)]));
        assert!(preview("envois").unwrap_err().contains("une reprise en dépend"));
        wipe("actions").unwrap();
        wipe("copies").unwrap();
        let left: Value = serde_json::from_str(&memory::text(Sealed::Directory).unwrap().unwrap()).unwrap();
        assert_eq!((left.as_array().unwrap().len(), &left[0]["token"]), (1, &json!("deux")));
        let before = memory::text(Sealed::Campaign);
        assert!(preview("recusCampagnes").is_err());
        assert!(clear("recusCampagnes", &print(&before.clone().unwrap().unwrap())).is_err());
        assert_eq!(memory::text(Sealed::Campaign), before);
        // La durée du journal survit à son contenu.
        wipe("interventions").unwrap();
        assert_eq!(memory::text(Sealed::Interventions).unwrap().unwrap(), r#"{"days":90,"lines":[]}"#);
    }
    #[test]
    fn effacer_une_campagne_gardee_ne_touche_pas_aux_recus() {
        let coffre = profile();
        let before = memory::text(Sealed::Campaign);
        coffre.write(Usage::Campagnes, "essai", &json!({"nom":"Banc"})).unwrap();
        assert_ne!(Usage::Campagnes.name(), Part::Campaign.name());
        assert!(preview(Part::Campaign.name()).is_err());
        wipe(Usage::Campagnes.name()).unwrap();
        assert!(!files(&coffre).contains(&Usage::Campagnes));
        assert_eq!(memory::text(Sealed::Campaign), before);
    }
    #[test]
    fn sans_apercu_exact_rien_ne_part() {
        let coffre = profile();
        let (before, kept) = (texts(), files(&coffre));
        for name in ["envois", "actions", "copies", "interventions", "generateur", "console", "parc"] {
            for bad in ["", "vide", "illisible"] {
                assert_eq!(clear(name, bad).unwrap_err(), CHANGED, "{name}");
            }
        }
        for name in ["", "tout", "../parc", "campagne"] {
            assert!(preview(name).is_err() && clear(name, "").is_err());
        }
        assert_eq!(texts(), before);
        assert_eq!(files(&coffre), kept);
        let seen = preview("envois").unwrap();
        memory::put(Sealed::Sends, Some(Some(&json!([sent(now(), 0)]).to_string())));
        // Seuls les envois ont changé. Recréer tout le profil modifierait aussi
        // les dates des autres registres si la seconde change en cours d’essai.
        let changed = texts();
        assert_ne!(changed[0], before[0]);
        assert_eq!(changed[1..], before[1..]);
        assert_eq!(clear("envois", string(&seen["seal"])).unwrap_err(), CHANGED);
        assert_eq!(texts(), changed);
        assert_eq!(files(&coffre), kept);
        let seen = preview("carnet").unwrap();
        coffre.write(Usage::Carnet, "serveur\nautre", &json!({"revision":1,"rows":[]})).unwrap();
        assert_eq!(clear("carnet", string(&seen["seal"])).unwrap_err(), CHANGED);
        coffre.erase(Usage::Carnet, "serveur\nautre").unwrap();
        assert_eq!((texts(), files(&coffre)), (changed, kept));
    }
    #[test]
    fn illisible_ou_refuse_ne_passe_jamais_pour_vide() {
        profile();
        for which in Sealed::ALL {
            memory::put(which, Some(None));
        }
        let rows = stores();
        assert!(rows.iter().all(|r| r["problem"] == "Illisible" && r["count"].is_null()));
        // Les relevés illisibles ne font pas partir les reçus du même registre en silence.
        assert_eq!(preview("copies").unwrap_err(), SHARED);
        assert!(clear("copies", "illisible").is_err());
        assert_eq!(memory::text(Sealed::Directory), Some(None));
        assert!(preview("actions").unwrap()["effects"].to_string().contains("partent aussi"));
        for name in ["actions", "recusCampagnes", "envois"] {
            wipe(name).unwrap();
        }
        assert_eq!(memory::text(Sealed::Campaign), None);
        memory::refuse(Sealed::Interventions, Refusal::All);
        let row = stores().into_iter().find(|r| r["usage"] == "interventions").unwrap();
        assert_eq!((&row["problem"], &row["erase"]), (&json!("Inaccessible"), &json!(false)));
        assert!(preview("interventions").is_err());
        memory::refuse(Sealed::Interventions, Refusal::None);
    }
}
