//! Serveurs connus de ce poste, avec l’origine de chaque réglage. Lecture locale :
//! aucun réseau, aucun certificat ouvert, rien d’enregistré. Un fichier absent et
//! un fichier sans adresse HTTPS utilisable restent deux réponses différentes.
use super::{
    approved, checked, client, config, detected, files, info, parse, read_local, read_source,
    Fields, Path, PathBuf, Value,
};
use serde_json::json;

const PROFILE: &str = "Profil WAPTEXT";
const CONSOLE: &str = "Console WAPT";
const NOT_CHECKED: &str = "Ce réglage coupe la vérification HTTPS. WAPTEXT la garde active.";
const NO_FILE: &str =
    "Le fichier CA de ce réglage n’est pas utilisable ici. Choisissez-le avec « Choisir le fichier CA ».";
const BAD_PROFILE: &str =
    "Le profil enregistré par WAPTEXT est illisible ou modifié. Enregistrez de nouveau le serveur.";
const BAD_CONSOLE: &str =
    "La console WAPT de ce profil Windows n’indique aucune adresse HTTPS utilisable.";
const BAD_AGENT: &str = "Le client WAPT trouvé n’indique aucune adresse HTTPS utilisable.";
const DISAGREE: &str = "La console et le client WAPT n’indiquent pas le même serveur. Au premier lancement, WAPTEXT retient celui de la console.";

/// Profil enregistré. `Err` signale un fichier présent mais inutilisable.
pub(super) fn saved() -> Result<Option<Fields>, ()> {
    let path = config().map_err(|_| ())?;
    if !path.exists() {
        return Ok(None);
    }
    let raw = read_local(&path).map_err(|_| ())?;
    checked(&raw).map_err(|_| ())?;
    let mut fields = parse(&raw).map_err(|_| ())?;
    fields.insert("source".into(), PROFILE.into());
    Ok(Some(fields))
}

fn found_by(origin: &str) -> &'static str {
    match origin {
        "Sélection de la session" => "choisi pendant cette session",
        "Service Windows" => "trouvé par le service Windows",
        "Registre Windows" => "trouvé par le registre Windows",
        "Program Files" => "trouvé dans Program Files",
        _ => "trouvé dans un dossier habituel",
    }
}

fn folder(exe: &Path) -> String {
    exe.parent().unwrap_or(exe).display().to_string()
}

/// Réglage déposé avec WAPTEXT : adresse, puis vrai s’il est à côté du programme.
type Deposited = Option<(String, bool)>;

pub(crate) fn servers() -> Value {
    let deposited = crate::master::server().map(|s| (s, crate::master::portable_active()));
    describe(&client::detect(), deposited)
}

fn describe(
    client: &Result<(PathBuf, &'static str), &'static str>,
    deposited: Deposited,
) -> Value {
    let mut notes: Vec<String> = vec![];
    // L’ordre est celui des priorités de WAPTEXT.
    let mut rows: Vec<(Fields, String)> = vec![];
    match saved() {
        Ok(Some(fields)) => rows.push((
            fields,
            "Enregistré par WAPTEXT dans ce profil Windows.".into(),
        )),
        Ok(None) => (),
        Err(()) => notes.push(BAD_PROFILE.into()),
    }
    let mut known = vec![];
    for (title, path) in files(client.as_ref().ok().map(|(exe, _)| exe.as_path())) {
        let Some(path) = path else { continue };
        let Ok(fields) = read_source(title, &path) else {
            // Beaucoup de postes n’ont pas la console. Son absence ne se signale pas.
            if title != CONSOLE {
                notes.push(BAD_AGENT.into());
            } else if path.exists() {
                notes.push(BAD_CONSOLE.into());
            }
            continue;
        };
        let origin = match client {
            Ok((exe, by)) if title != CONSOLE => {
                format!("Client WAPT installé dans {}, {}.", folder(exe), found_by(by))
            }
            _ => "Réglage de la console WAPT dans ce profil Windows.".into(),
        };
        known.push(fields.clone());
        rows.push((fields, origin));
    }
    if known.len() == 2 && known[0]["wapt_server"] != known[1]["wapt_server"] {
        notes.push(DISAGREE.into());
    }
    if let Some((server, portable)) = deposited {
        let (title, origin) = if portable {
            (
                "Configuration portable",
                "WAPTEXT-Master.json, à côté du programme.",
            )
        } else {
            (
                "Configuration du poste",
                "WAPTEXT-Master.json, déposé sur ce PC pour tous les comptes.",
            )
        };
        rows.push((
            Fields::from([
                ("source".into(), title.into()),
                ("wapt_server".into(), server),
                ("verify_cert".into(), "1".into()),
            ]),
            origin.into(),
        ));
    }
    if crate::master::refused() {
        notes.push(crate::master::summary());
    }
    let mut list: Vec<Value> = vec![];
    for (fields, origin) in &rows {
        // `verify_cert` est lu comme au premier lancement, réglage par réglage.
        let Some((server, certificate, source)) = detected(std::slice::from_ref(fields)) else {
            continue;
        };
        // Deux réglages identiques forment une seule carte, avec leurs deux origines.
        if let Some(twin) = list
            .iter_mut()
            .find(|c| c["server"] == server && c["certificate"] == certificate)
        {
            twin["origin"] = json!(format!(
                "{} Identique au réglage « {source} ».",
                crate::string(&twin["origin"])
            ));
            continue;
        }
        let mut card = info(server, certificate, source, &Fields::new());
        // Le certificat de signature et le compte n’ont rien à faire sur ces cartes.
        for key in ["personal", "personalRemote", "windowsUser"] {
            card.as_object_mut().unwrap().remove(key);
        }
        let used = source == PROFILE;
        let ready = used || approved(server, certificate, "verify_cert", &known, None);
        let off = fields.get("verify_cert").is_some_and(|v| {
            ["no", "false", "disabled", "off", "none", "0"]
                .iter()
                .any(|k| v.eq_ignore_ascii_case(k))
        });
        card["used"] = json!(used);
        card["ready"] = json!(ready);
        card["origin"] = json!(origin);
        card["note"] = json!(if !ready {
            NO_FILE
        } else if off {
            NOT_CHECKED
        } else {
            ""
        });
        list.push(card);
    }
    let (state, text) = match client {
        Ok((exe, by)) => (
            "found",
            format!("Client WAPT {} : {}.", found_by(by), folder(exe)),
        ),
        Err(client::ABSENT) => (
            "absent",
            "Aucun client WAPT trouvé sur ce PC. La connexion reste possible, mais les déploiements en ont besoin.".into(),
        ),
        Err(reason) => (
            "refused",
            format!("Client WAPT non retenu. {}.", reason.trim_end_matches('.')),
        ),
    };
    json!({"list":list,"notes":notes,"client":{"state":state,"text":text}})
}

// Comme les autres essais qui enregistrent un profil, hors de Windows.
#[cfg(all(test, not(windows)))]
#[path = "servers_tests.rs"]
mod tests;
