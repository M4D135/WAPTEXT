//! Lien vers un poste, une recherche, une fiche de l’annuaire ou un écran. Il se colle dans
//! un message et s’ouvre dans le WAPTEXT du collègue, avec ses propres droits. Il ne porte
//! ni serveur, ni compte, ni action. La cible est relue à l’ouverture : absente ou
//! partagée, elle s’explique et rien ne s’ouvre.
use crate::{queries::identity, string, TOOLS};
use serde_json::{json, Value};
use std::fmt::{self, Write};

/// Taille maximale du texte collé, commande comprise.
pub(crate) const LIMIT: usize = 1024;
const SEARCH: usize = 200;
const COMMAND: &str = "waptext-cli.exe open ";
const UNREAD: &str = "Lien WAPTEXT non reconnu. Copiez-le de nouveau en entier.";
const OFF: &str = "Fonction désactivée dans la configuration.";
/// Mot écrit dans le lien et type d’objet de l’explorateur AD.
const CARDS: &[(&str, &str)] = &[
    ("compte", "user"),
    ("groupe", "group"),
    ("ordinateur", "computer"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Link {
    Page(&'static str),
    Host(String),
    Search(String),
    /// Type et identifiant unique de l’objet.
    Card(&'static str, String),
}

/// Un lien se colle aussi dans une invite de commandes. N’y figurent que des caractères
/// sans effet : « % » y serait remplacé, d’où « ~ » et l’octet. Une espace s’écrit « + ».
fn encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        match b {
            // Un tiret en tête se lirait comme une option.
            b'-' if out.is_empty() => out.push_str("~2D"),
            b'-' | b'.' | b'_' => out.push(b as char),
            _ if b.is_ascii_alphanumeric() => out.push(b as char),
            b' ' => out.push('+'),
            _ => {
                let _ = write!(out, "~{b:02X}");
            }
        }
    }
    out
}
/// Une seule écriture est admise pour un même texte. Le reste n’est pas un lien.
fn decode(code: &str) -> Option<String> {
    let mut out = vec![];
    let mut rest = code.bytes();
    while let Some(b) = rest.next() {
        out.push(match b {
            b'+' => b' ',
            b'~' => {
                let pair = [rest.next()?, rest.next()?];
                u8::from_str_radix(std::str::from_utf8(&pair).ok()?, 16).ok()?
            }
            _ => b,
        })
    }
    let text = String::from_utf8(out).ok()?;
    (encode(&text) == code
        && text.trim() == text
        && !text.is_empty()
        && !text.chars().any(char::is_control))
    .then_some(text)
}
fn guid(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

impl fmt::Display for Link {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Page(page) => write!(f, "{page}"),
            Self::Host(name) => write!(f, "poste {}", encode(name)),
            Self::Search(text) => write!(f, "recherche {}", encode(text)),
            Self::Card(kind, id) => {
                let word = CARDS.iter().find(|c| c.1 == *kind).map_or("", |c| c.0);
                write!(f, "fiche {word} {id}")
            }
        }
    }
}

/// Bouton d’une fiche de l’explorateur. Une unité n’a pas de lien.
pub(crate) fn button(row: &Value) -> String {
    let (kind, id) = (string(&row["kind"]), string(&row["id"]));
    if !guid(id) || !CARDS.iter().any(|c| c.1 == kind) {
        return String::new();
    }
    format!(
        r#"<button class="outline" data-command="link" data-link="{kind}:{id}">Copier le lien</button>"#
    )
}

/// Les mots placés après `open`, dans la console, la CLI ou un lien.
pub(crate) fn target(words: &[&str]) -> Result<Link, String> {
    let is = |word: &str, wanted: &str| word.eq_ignore_ascii_case(wanted);
    match words {
        [page] => TOOLS
            .iter()
            .find(|t| is(t, page))
            .map(|t| Link::Page(t))
            .ok_or_else(|| "Écran inconnu. Utilisez pages.".into()),
        [kind, code] if is(kind, "poste") => decode(code)
            .filter(|name| name.len() <= 255 && !name.contains(char::is_whitespace))
            .map(Link::Host)
            .ok_or_else(|| UNREAD.into()),
        [kind, code] if is(kind, "recherche") => decode(code)
            .filter(|text| text.chars().count() <= SEARCH)
            .map(Link::Search)
            .ok_or_else(|| UNREAD.into()),
        [kind, card, id] if is(kind, "fiche") && guid(id) => CARDS
            .iter()
            .find(|c| is(card, c.0))
            .map(|c| Link::Card(c.1, id.to_ascii_lowercase()))
            .ok_or_else(|| UNREAD.into()),
        _ => Err(UNREAD.into()),
    }
}
/// Un lien tel qu’il a été reçu : la commande entière, l’argument de lancement ou la cible seule.
pub(crate) fn read(text: &str) -> Result<Link, String> {
    let text = text.trim();
    if text.is_empty() || text.len() > LIMIT || text.chars().any(char::is_control) {
        return Err(UNREAD.into());
    }
    let words = text
        .split(' ')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>();
    let is = |i: usize, wanted: &[&str]| {
        words
            .get(i)
            .is_some_and(|w| wanted.iter().any(|x| w.eq_ignore_ascii_case(x)))
    };
    // PowerShell demande « .\ » devant un programme du dossier courant.
    if is(
        0,
        &[
            "waptext-cli.exe",
            "waptext-cli",
            ".\\waptext-cli.exe",
            ".\\waptext-cli",
        ],
    ) && is(1, &["open"])
    {
        return target(&words[2..]);
    }
    if is(
        0,
        &["waptext.exe", "waptext", ".\\waptext.exe", ".\\waptext"],
    ) && is(1, &["--open"])
    {
        return target(&words[2..]);
    }
    target(if is(0, &["open"]) {
        &words[1..]
    } else {
        &words
    })
}

/// Le seul poste du relevé qui porte ce nom, ce nom DNS ou cet UUID.
fn only(hosts: &[Value], id: &str) -> Result<usize, String> {
    let wanted = identity::key(id.trim_end_matches('.'));
    let named = |h: &Value| {
        ["name", "fqdn", "uuid"]
            .iter()
            .any(|k| identity::key(string(&h[*k]).trim_end_matches('.')) == wanted)
    };
    let found = hosts
        .iter()
        .enumerate()
        .filter(|(_, h)| named(h))
        .map(|(i, _)| i)
        .collect::<Vec<_>>();
    match found[..] {
        [] => Err(format!("Aucun poste de ce relevé ne répond à {id}. Il a été retiré, renommé, ou votre compte WAPT ne le voit pas. Rien ne s’est ouvert.")),
        [i] if crate::domenia::sure(hosts, i) => Ok(i),
        [_] => Err(format!("L’identité WAPT de {id} est incertaine dans ce relevé. Vérifiez sa fiche dans Postes. Rien ne s’est ouvert.")),
        _ => Err(format!("{} postes répondent à {id} dans ce relevé. Demandez un lien copié depuis la bonne fiche. Rien ne s’est ouvert.", found.len())),
    }
}

/// Cible à ouvrir dans la page, relue dans le relevé de cette session. Une fiche AD est
/// relue ensuite par l’explorateur, avec l’identité du collègue.
fn open(
    link: &Link,
    hosts: &[Value],
    revision: u64,
    off: &dyn Fn(&str) -> bool,
) -> Result<Value, String> {
    let page = match link {
        Link::Page(page) => page,
        Link::Host(_) => "Accueil",
        Link::Search(_) => "Postes",
        Link::Card(..) => "Annuaire",
    };
    if off(page) {
        return Err(OFF.into());
    }
    Ok(match link {
        Link::Page(page) => json!({"kind":"page","page":page}),
        Link::Card(kind, id) => json!({"kind":"card","key":format!("{kind}:{id}")}),
        // Sans relevé, rien ne permet de vérifier la cible. La page garde le lien.
        _ if revision == 0 => json!({"kind":"wait"}),
        Link::Search(text) => json!({"kind":"search","text":text}),
        Link::Host(id) => json!({"kind":"host","index":only(hosts, id)?,"revision":revision}),
    })
}
/// Le texte à coller. Un poste reçoit le premier nom qui le désigne seul.
fn copy(v: &Value, hosts: &[Value], revision: u64) -> Result<Value, String> {
    let link = match string(&v["on"]) {
        "host" => {
            let i = v["index"].as_u64().and_then(|i| usize::try_from(i).ok());
            let host = i
                .and_then(|i| hosts.get(i))
                .filter(|_| v["revision"] == json!(revision));
            let host =
                host.ok_or("Le relevé WAPT a changé. Rouvrez la fiche avant de copier son lien.")?;
            let name = ["name", "fqdn", "uuid"]
                .iter()
                .map(|k| string(&host[*k]))
                .find(|id| !id.is_empty() && only(hosts, id).ok() == i)
                .ok_or("Aucun nom ne désigne ce poste seul dans le relevé. Un lien ouvrirait peut-être un autre poste.")?;
            Link::Host(name.into())
        }
        "search" => {
            let text = string(&v["text"]);
            if text.is_empty() {
                return Err("Écrivez une recherche avant de copier son lien.".into());
            }
            Link::Search(text.into())
        }
        kind => {
            let card = CARDS
                .iter()
                .find(|c| c.1 == kind)
                .ok_or("Lien indisponible pour cet objet.")?;
            Link::Card(card.1, string(&v["id"]).to_ascii_lowercase())
        }
    };
    let text = format!("{COMMAND}{link}");
    // Le lien se relit ici comme il le sera chez le collègue.
    if read(&text).as_ref() != Ok(&link) {
        return Err("Cette cible est trop longue ou illisible pour un lien.".into());
    }
    Ok(json!({"text":text}))
}

pub(crate) fn handle(
    v: &Value,
    hosts: &[Value],
    revision: u64,
    off: &dyn Fn(&str) -> bool,
) -> Result<Value, String> {
    if off("links") {
        return Err(OFF.into());
    }
    match string(&v["op"]) {
        "open" => open(&read(string(&v["text"]))?, hosts, revision, off),
        "copy" => copy(v, hosts, revision),
        _ => Err("Demande de lien inconnue.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "c553bd9c-ec8e-8a5a-23f5-6f0d875ec385";
    fn hosts() -> Vec<Value> {
        let host = |n: u32, name: &str, domain: &str| json!({"name":name,"fqdn":format!("{name}.{domain}"),"uuid":format!("10000000-0000-4000-8000-{n:012}"),"reachable":true});
        vec![
            host(1, "PC-01", "exemple.invalid"),
            host(2, "PC-02", "exemple.invalid"),
            host(3, "PC-02", "autre.invalid"),
            json!({"name":"PC-04","fqdn":"PC-04.exemple.invalid","uuid":"","reachable":true}),
        ]
    }
    fn ask(v: Value) -> Result<Value, String> {
        handle(&v, &hosts(), 7, &|_| false)
    }
    fn opened(text: &str) -> Result<Value, String> {
        ask(json!({"op":"open","text":text}))
    }
    #[test]
    fn un_lien_se_relit_a_l_identique() {
        for text in [
            "PC-01",
            "site:\"AA\" statut:erreur",
            "é ~ % & | > ^ $(x) `y`",
            "-json",
            "--demo",
            "a+b",
        ] {
            let link = Link::Search(text.into());
            assert_eq!(
                read(&format!("{COMMAND}{link}")),
                Ok(link.clone()),
                "{text}"
            );
            let code = link.to_string();
            let safe = |c: char| c.is_ascii_alphanumeric() || " +-._~".contains(c);
            assert!(code.chars().all(safe) && !code.contains(" -"), "{code}");
        }
        for text in [
            "waptext-cli.exe open poste PC-01",
            "  WAPTEXT-CLI open POSTE PC-01 ",
            ".\\waptext-cli.exe open poste PC-01",
            "WAPTEXT.exe --open poste PC-01",
            "open poste PC-01",
            "poste PC-01",
        ] {
            assert_eq!(read(text), Ok(Link::Host("PC-01".into())), "{text}");
        }
        assert_eq!(read("open postes"), Ok(Link::Page("Postes")));
        assert_eq!(
            read(&format!("fiche Groupe {}", ID.to_uppercase())),
            Ok(Link::Card("group", ID.into()))
        );
    }
    #[test]
    fn tout_le_reste_est_refuse() {
        let long = format!("open recherche {}", "a".repeat(SEARCH + 1));
        for text in [
            "",
            "open",
            "open System",
            "open poste",
            "open poste PC-01 PC-02",
            "open poste PC-01;calc",
            "open poste PC%2D01",
            "open poste ~50C-01",
            "open poste ~5",
            "open poste ~zz",
            "open poste ~+5",
            "open poste ~2d01",
            "open poste +PC-01",
            "open poste PC+01",
            "open recherche ~FF",
            "open recherche ~0A",
            "open recherche a~0Db",
            "open fiche compte PC-01",
            "open fiche serveur c553bd9c-ec8e-8a5a-23f5-6f0d875ec385",
            "open redemarrer PC-01",
            "waptext-cli.exe --sso open poste PC-01",
            "waptext-cli.exe restart PC-01",
            "WAPTEXT.exe --poste PC-01",
            "https://exemple.invalid/poste/PC-01",
            "open poste PC-01\nopen poste PC-02",
            &long,
            &format!("open recherche {}", "a".repeat(LIMIT)),
        ] {
            assert!(read(text).is_err(), "{text}");
        }
    }
    #[test]
    fn la_cible_se_relit_dans_le_releve() {
        assert_eq!(
            opened("open poste pc-01"),
            Ok(json!({"kind":"host","index":0,"revision":7}))
        );
        assert_eq!(
            opened("open poste PC-02.autre.invalid").unwrap()["index"],
            2
        );
        assert_eq!(
            opened("open poste 10000000-0000-4000-8000-000000000002").unwrap()["index"],
            1
        );
        for (text, said) in [
            ("open poste PC-09", "Aucun poste"),
            ("open poste PC-02", "2 postes répondent"),
            ("open poste PC-04", "incertaine"),
        ] {
            let error = opened(text).unwrap_err();
            assert!(
                error.contains(said) && error.ends_with("Rien ne s’est ouvert."),
                "{error}"
            );
        }
        assert_eq!(
            opened("open recherche site~3AAA"),
            Ok(json!({"kind":"search","text":"site:AA"}))
        );
        assert_eq!(
            opened(&format!("open fiche compte {ID}")),
            Ok(json!({"kind":"card","key":format!("user:{ID}")}))
        );
        // Sans relevé, un poste ne s’ouvre pas à l’aveugle.
        let blind =
            |text: &str| handle(&json!({"op":"open","text":text}), &[], 0, &|_| false).unwrap();
        assert_eq!(blind("open poste PC-01"), json!({"kind":"wait"}));
        assert_eq!(blind("open recherche AA"), json!({"kind":"wait"}));
        assert_eq!(blind("open Postes")["page"], "Postes");
    }
    #[test]
    fn le_lien_copie_designe_un_seul_poste() {
        let copied = |i: u64| ask(json!({"op":"copy","on":"host","index":i,"revision":7}));
        assert_eq!(
            copied(0).unwrap()["text"],
            "waptext-cli.exe open poste PC-01"
        );
        // Un homonyme passe par son nom DNS. Sans identité fiable, aucun lien.
        assert_eq!(
            copied(2).unwrap()["text"],
            "waptext-cli.exe open poste PC-02.autre.invalid"
        );
        assert!(copied(3).unwrap_err().contains("un autre poste"));
        assert!(copied(9).is_err());
        assert!(ask(json!({"op":"copy","on":"host","index":0,"revision":6}))
            .unwrap_err()
            .contains("a changé"));
        for i in 0..3 {
            let text = copied(i).unwrap()["text"].clone();
            assert_eq!(opened(string(&text)).unwrap()["index"], i);
        }
        let search = ask(json!({"op":"copy","on":"search","text":"site:\"AA\" & calc"})).unwrap();
        assert_eq!(
            search["text"],
            "waptext-cli.exe open recherche site~3A~22AA~22+~26+calc"
        );
        assert_eq!(
            opened(string(&search["text"])).unwrap()["text"],
            "site:\"AA\" & calc"
        );
        let card = ask(json!({"op":"copy","on":"group","id":ID})).unwrap();
        assert_eq!(
            card["text"],
            format!("waptext-cli.exe open fiche groupe {ID}")
        );
        for bad in [
            json!({"op":"copy","on":"search","text":" "}),
            json!({"op":"copy","on":"search","text":"é".repeat(SEARCH + 1)}),
            json!({"op":"copy","on":"user","id":"CN=Camille"}),
            json!({"op":"copy","on":"ou","id":ID}),
            json!({"op":"send","text":"open Postes"}),
        ] {
            assert!(ask(bad.clone()).is_err(), "{bad}");
        }
    }
    #[test]
    fn le_bouton_d_une_fiche_ne_porte_que_son_identifiant() {
        let html = button(&json!({"kind":"user","id":ID,"dn":"CN=Camille,DC=exemple,DC=invalid"}));
        assert!(html.contains(&format!("data-link=\"user:{ID}\"")) && !html.contains("CN="));
        for row in [
            json!({"kind":"ou","id":ID}),
            json!({"kind":"user","id":"\"><b>"}),
            json!({"kind":"user"}),
        ] {
            assert_eq!(button(&row), "");
        }
    }
    #[test]
    fn un_ecran_coupe_ne_s_ouvre_pas_par_un_lien() {
        let with = |key: &str, text: &str| {
            handle(&json!({"op":"open","text":text}), &hosts(), 7, &|id| {
                id == key
            })
        };
        for (key, text) in [
            ("links", "open Postes"),
            ("Accueil", "open poste PC-01"),
            ("Postes", "open recherche AA"),
            ("Postes", "open Postes"),
            (
                "Annuaire",
                "open fiche compte c553bd9c-ec8e-8a5a-23f5-6f0d875ec385",
            ),
        ] {
            assert_eq!(with(key, text), Err(OFF.into()), "{text}");
            assert!(with("autre", text).is_ok(), "{text}");
        }
    }
}
