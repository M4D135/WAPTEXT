//! État de WAPTEXT : ce qui est prêt et ce qui manque sur ce PC. Rien n’est écrit ni envoyé.
//! `text` est pour l’écran. `brief` part dans le bilan copié : des présences et des nombres,
//! jamais un nom, un code, une adresse ou un chemin.
use crate::{master, profile, string, studio::locations};
use serde_json::{json, Value};
use std::path::Path;

fn row(id: &str, state: &str, text: impl Into<String>, brief: impl Into<String>) -> Value {
    json!({"id":id,"state":state,"text":text.into(),"brief":brief.into()})
}
fn count(n: usize) -> String {
    format!("{n} {}", if n > 1 { "lieux" } else { "lieu" })
}
fn folder(dir: &Path, found: Result<(), &str>, portable: bool) -> Value {
    match found {
        Ok(()) => row(
            "folder",
            "ok",
            format!("{} · {}", dir.display(), if portable { "configuration portable" } else { "réglages dans le profil Windows" }),
            if portable { "disque local, configuration portable" } else { "disque local, réglages du profil Windows" },
        ),
        Err(reason) => row(
            "folder",
            "check",
            format!("{} · {reason} Copiez le dossier complet sur un disque local, puis lancez WAPTEXT.exe depuis cette copie.", dir.display()),
            "emplacement à vérifier",
        ),
    }
}
fn server(found: Result<Value, String>) -> Value {
    let known = match found {
        Ok(v) => v,
        Err(reason) => return row("server", "check", reason, "profil illisible"),
    };
    match (string(&known["server"]), known["source"] == "Profil WAPTEXT") {
        ("", _) => row("server", "check", "Aucun serveur enregistré ni trouvé sur ce PC.", "absent"),
        (address, true) => row("server", "ok", format!("{address} · enregistré dans ce profil Windows"), "enregistré"),
        (address, false) => row("server", "check", format!("{address} · trouvé, pas encore enregistré"), "trouvé, non enregistré"),
    }
}
fn client(about: &Value) -> Value {
    let (state, brief) = match string(&about["state"]) {
        "found" => ("ok", "trouvé"),
        "absent" => ("check", "absent"),
        _ => ("check", "non retenu"),
    };
    row("client", state, string(&about["text"]), brief)
}
fn common(refused: bool, summary: String, present: bool, portable: bool) -> Value {
    let (state, brief) = match (refused, present, portable) {
        (true, ..) => ("check", "refusé"),
        (_, true, true) if summary.contains("Copie de sécurité impossible") => ("check", "présent, sans copie de sécurité"),
        (_, true, true) => ("ok", "présent, configuration portable"),
        (_, true, _) => ("ok", "présent, commun à ce PC"),
        (_, _, true) => ("ok", "à créer au premier enregistrement"),
        _ => ("none", "absent"),
    };
    let text = if refused { "Refusé à l’ouverture. La raison est dans le bandeau en haut de l’écran.".into() } else { summary };
    row("master", state, text, brief)
}
fn places(found: Result<(usize, usize), String>, fleet: bool) -> Value {
    match found {
        Err(_) => row("places", "check", "Lieux enregistrés illisibles. Le référentiel intégré sert en attendant.", "illisibles"),
        Ok((0, _)) => row("places", "none", "Aucun lieu enregistré.", "aucun lieu"),
        Ok((all, 0)) => row("places", "ok", format!("{} · aucun sans code", count(all)), format!("{}, aucun sans code", count(all))),
        // Le relevé peut encore donner un code par le nom de l’unité.
        Ok((all, n)) if !fleet => row(
            "places",
            "none",
            format!("{} · {n} sans code inscrit. À confirmer après la lecture du parc.", count(all)),
            format!("{}, {n} sans code inscrit, parc non lu", count(all)),
        ),
        Ok((all, n)) => row("places", "check", format!("{} · {n} sans code", count(all)), format!("{}, {n} sans code", count(all))),
    }
}
fn certificates(list: &[Value]) -> Value {
    if list.is_empty() {
        return row("certificates", "none", "Dates lues une fois le serveur enregistré.", "non lus");
    }
    let mut text = vec![];
    let mut brief = vec![];
    for c in list {
        let name = if c["kind"] == "ca" { "autorité" } else { "personnel" };
        let day = string(&c["day"]);
        let (long, short) = match string(&c["state"]) {
            "ok" => (format!("valable jusqu’au {day}"), "valable"),
            "soon" => (format!("expire le {day}"), "expire dans moins de 30 jours"),
            "expired" => (format!("expiré depuis le {day}"), "expiré"),
            "early" => ("pas encore valable".into(), "pas encore valable"),
            "network" => ("sur un partage réseau, date non lue".into(), "date non lue"),
            "none" if name == "autorité" => ("celles de Windows".into(), "celles de Windows"),
            "none" => ("aucun".into(), "aucun"),
            _ => ("date de fin inconnue".into(), "date inconnue"),
        };
        text.push(format!("{name} : {long}"));
        brief.push(format!("{name} : {short}"));
    }
    let any = |states: &[&str]| list.iter().any(|c| states.contains(&string(&c["state"])));
    let state = if any(&["expired", "soon", "early"]) {
        "check"
    } else if any(&["ok"]) && !any(&["unknown", "network"]) {
        "ok"
    } else {
        "none"
    };
    let mut all = text.join(" · ");
    if let Some(first) = all.get(..1).map(str::to_uppercase) {
        all.replace_range(..1, &first);
    }
    row("certificates", state, all, brief.join(", "))
}
/// `dates` : la case « Dates de fin des certificats » est active.
pub(crate) fn read(hosts: &[Value], dates: bool) -> Value {
    let (dir, found) = master::folder();
    let (refused, portable) = (master::refused(), master::portable_active());
    let mut rows = vec![
        folder(&dir, found, portable),
        server(profile::reading()),
        client(&profile::servers()["client"]),
        common(refused, master::summary(), master::current().is_some(), portable),
        places(locations::uncoded(hosts), !hosts.is_empty()),
    ];
    if dates {
        rows.push(certificates(&profile::certificates(false)));
    }
    json!({"rows":rows,"version":env!("CARGO_PKG_VERSION")})
}

#[cfg(test)]
mod tests {
    use super::*;
    const SECRETS: &[&str] = &["Astral", "VA", "wapt.example", "https", "C:", "Dossier Fictif", "44.2", "Partage"];
    fn sure(v: &Value, id: &str, state: &str) {
        assert_eq!((&v["id"], &v["state"]), (&json!(id), &json!(state)), "{v}");
        let brief = string(&v["brief"]);
        assert!(!brief.is_empty() && SECRETS.iter().all(|s| !brief.contains(s)), "{brief}");
    }
    #[test]
    fn chaque_ligne_dit_son_etat_sans_rien_livrer_dans_le_bilan() {
        let dir = Path::new(r"C:\Dossier Fictif");
        sure(&folder(dir, Ok(()), true), "folder", "ok");
        sure(&folder(dir, Err("Partage réseau."), false), "folder", "check");
        let at = |source| Ok(json!({"server":"https://wapt.example.invalid","source":source}));
        sure(&server(at("Profil WAPTEXT")), "server", "ok");
        sure(&server(at("Console WAPT")), "server", "check");
        sure(&server(Ok(json!({"server":"","source":""}))), "server", "check");
        sure(&server(Err("Profil https://wapt.example.invalid".into())), "server", "check");
        for (state, expected) in [("found", "ok"), ("absent", "check"), ("refused", "check"), ("", "check")] {
            sure(&client(&json!({"state":state,"text":r"C:\Dossier Fictif"})), "client", expected);
        }
        let text = || String::from(r"C:\Dossier Fictif Astral");
        sure(&common(true, text(), false, false), "master", "check");
        sure(&common(false, text(), true, true), "master", "ok");
        sure(&common(false, text(), false, true), "master", "ok");
        sure(&common(false, "Copie de sécurité impossible".into(), true, true), "master", "check");
        sure(&common(false, text(), false, false), "master", "none");
    }
    #[test]
    fn un_lieu_sans_code_attend_le_parc_avant_l_alerte() {
        sure(&places(Ok((0, 0)), true), "places", "none");
        sure(&places(Ok((4, 0)), false), "places", "ok");
        sure(&places(Ok((4, 2)), false), "places", "none");
        sure(&places(Ok((4, 2)), true), "places", "check");
        sure(&places(Err("Astral".into()), true), "places", "check");
        assert_eq!(places(Ok((1, 1)), true)["brief"], "1 lieu, 1 sans code");
    }
    #[test]
    fn une_date_inconnue_n_est_ni_bonne_ni_alarmante() {
        let c = |kind: &str, state: &str| json!({"kind":kind,"state":state,"day":"12/03/2027"});
        for (ca, own, expected) in [
            ("ok", "none", "ok"), ("ok", "ok", "ok"), ("ok", "soon", "check"), ("expired", "ok", "check"), ("early", "none", "check"),
            ("ok", "unknown", "none"), ("ok", "network", "none"), ("none", "none", "none"), ("expired", "unknown", "check"),
        ] {
            sure(&certificates(&[c("ca", ca), c("personal", own)]), "certificates", expected);
        }
        sure(&certificates(&[]), "certificates", "none");
        assert_eq!(certificates(&[c("ca", "ok"), c("personal", "none")])["text"], "Autorité : valable jusqu’au 12/03/2027 · personnel : aucun");
    }
    #[test]
    fn la_lecture_rend_toutes_ses_lignes_sans_les_dates_coupees() {
        let ids = |v: Value| v["rows"].as_array().unwrap().iter().map(|r| string(&r["id"]).to_owned()).collect::<Vec<_>>();
        assert_eq!(ids(read(&[], true)), ["folder", "server", "client", "master", "places", "certificates"]);
        assert_eq!(ids(read(&[], false)).len(), 5);
    }
}
