//! Client `wapt-get` fictif. La console livrée lance ce programme pour chaque
//! demande à un poste. Ici, rien ne s’exécute : la commande reçue est lue, jouée
//! sur le parc et notée au journal.
use super::*;
use std::{ffi::OsString, fs, path::Path};

const AIDE: &str = "Usage: wapt-get.exe [options] action\n  list-hosts [options]\n  trigger-action <action> [arguments]\n";

/// `None` sans serveur fictif : la console lance alors le vrai programme. Une
/// réponse absente joue un client arrêté avant d’avoir répondu.
pub(crate) fn commande(args: &[OsString], arret: &dyn Fn() -> bool) -> Option<Option<(bool, String)>> {
    let banc = courant()?;
    let args = args.iter().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>();
    let (reponse, delai) = banc.etat().executer(&args);
    // Le serveur a déjà la demande. Un arrêt pendant l’attente ne la reprend pas.
    let debut = std::time::Instant::now();
    while debut.elapsed() < delai {
        if arret() {
            return Some(None);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Some(reponse)
}
/// Client posé dans le dossier de l’essai, s’il y en a un.
pub(crate) fn detecter() -> Option<PathBuf> {
    courant()?;
    let exe = PathBuf::from(std::env::var_os("WX_TEST_PORTABLE")?).join("wapt").join("wapt-get.exe");
    exe.is_file().then_some(exe)
}
/// Un fichier sans code et son réglage. La détection livrée y trouve le serveur.
pub(crate) fn poser(dossier: &Path) {
    let dossier = dossier.join("wapt");
    fs::create_dir_all(&dossier).expect("dossier du client fictif");
    fs::write(dossier.join("wapt-get.exe"), b"MZ client fictif").expect("client fictif");
    let reglage = format!("[global]\nwapt_server={SERVEUR}\nrepo_url={SERVEUR}/wapt\nverify_cert=1\n");
    fs::write(dossier.join("wapt-get.ini"), reglage).expect("réglage fictif");
}

impl Etat {
    pub(super) fn executer(&mut self, args: &[String]) -> (Option<(bool, String)>, Duration) {
        let ordre = args.first().map_or("", String::as_str);
        let prompte = |reponse| (Some(reponse), Duration::ZERO);
        match ordre {
            "--version" => {
                let version = if self.recente() { "2.7.0.19718" } else { "2.6.1.17765" };
                return prompte((true, format!("{version}\n")));
            }
            "--help" => return prompte((true, AIDE.into())),
            "list-hosts" | "trigger-action" => (),
            // Un autre programme du client, par exemple la signature de lecture.
            _ => return prompte((false, String::new())),
        }
        let cible = args.iter().position(|a| a == "-q").and_then(|i| args.get(i + 1));
        let cible = cible.cloned().unwrap_or_default();
        self.demandes.push(format!("wapt-get {ordre} {cible}"));
        let refus = |msg: &str| prompte((false, json!({"success":false,"msg":msg}).to_string()));
        let panne = self.panne(ordre, &[]);
        match &panne {
            Some(Genre::Coupee | Genre::Code(..) | Genre::Expiree) => return refus("Server unreachable"),
            Some(Genre::Refus(msg)) => return refus(msg),
            _ => (),
        }
        let suite = if ordre == "list-hosts" {
            self.chercher(&cible)
        } else {
            self.agir(args, &cible)
        };
        let delai = if let Some(Genre::Lente(duree)) = &panne { *duree } else { Duration::ZERO };
        let reponse = match panne {
            Some(Genre::Perdue) => None,
            Some(Genre::Illisible) => Some((true, "{\"success\":tr".into())),
            _ => Some(suite.map_or_else(
                |msg| (false, json!({"success":false,"msg":msg}).to_string()),
                |v| {
                    // WAPT 2.7 ne relit plus la réponse de l’agent : liste vide, et un message s’il a transmis.
                    if self.recente() && ordre == "trigger-action" {
                        let msg = if v.as_array().is_some_and(|l| !l.is_empty()) { "Actions launched: 1 " } else { "" };
                        return (true, json!({"success":true,"msg":msg,"result":[]}).to_string());
                    }
                    (true, json!({"success":true,"result":v}).to_string())
                },
            )),
        };
        (reponse, delai)
    }
    fn chercher(&self, cible: &str) -> Result<Value, &'static str> {
        let acces = self.acces(&self.signataire, VOIR);
        if acces == Acces::Aucun {
            return Err("forbidden");
        }
        let vus = self.postes.iter().filter(|p| p.uuid().eq_ignore_ascii_case(cible) && acces.voit(p));
        Ok(vus.map(|p| json!({"uuid":p.uuid(),"computer_fqdn":p.fiche["computer_fqdn"]})).collect())
    }
    fn agir(&mut self, args: &[String], cible: &str) -> Result<Value, &'static str> {
        let action = args.get(1).cloned().unwrap_or_default();
        let paquet = args.iter().find_map(|a| a.strip_prefix("packages=")).unwrap_or("").to_owned();
        let droits: &[&str] = if matches!(action.as_str(), "trigger_host_upgrade" | "trigger_host_update") {
            &["admin", "trigger_host_action", "trigger_host_upgrade"]
        } else {
            AGIR
        };
        let acces = self.acces(&self.signataire, droits);
        let rang = self.poste(cible).filter(|r| acces.voit(&self.postes[*r]));
        let tache = rang.and_then(|r| self.demander(r, &action, &paquet));
        let refuse = acces == Acces::Aucun;
        self.journal.push(json!({"route":"trigger-action","compte":self.signataire,"action":action,
            "paquet":paquet,"uuid":cible,"refus":refuse,"tache":tache}));
        if refuse {
            return Err("forbidden");
        }
        // Le serveur passe sans rien dire un poste sans liaison ou hors du périmètre.
        Ok(if tache.is_some() { json!([{"uuid":cible}]) } else { json!([]) })
    }
}
