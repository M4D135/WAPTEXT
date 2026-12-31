//! Journal opérateur en mémoire. Un ticket contient un code d'action connu
//! et deux horloges. Ni la requête ni la réponse ne sont conservées.
//! Les confirmations, les accès et les opérations restent dans le contrôleur.
mod journal;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::fmt::Write;
use std::time::Instant;
use time::OffsetDateTime;

const MAX_ENTRIES: usize = 256;
const PAGE: usize = 25;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Operation {
    Rename,
    Move,
    UserMove,
    GroupMove,
    AccountHarden,
    AccountEnforceExpiry,
    DirectoryEdit,
    AccountDisable,
    AccountExpiry,
    AccountForceChange,
    OuCreate,
    OuDelete,
    LeafDelete,
    AccountEnable,
    AccountUnlock,
    GroupCreate,
    GroupDelete,
    GroupAdd,
    GroupRemove,
    PasswordChange,
    PasswordReset,
    Deploy,
    Rights,
    Imaging,
    Restart,
    StartService,
    RestartService,
    ChangeService,
    SessionMessage,
    CloseSession,
    PlanRestart,
    CancelRestart,
    RefreshPolicies,
    SeriesRestart,
    PurgeCache,
    Wake,
    Scan,
    RemoveHost,
    CancelTask,
    Menu,
    Restore,
    Upload,
}

impl Operation {
    fn new(req: &Value) -> Option<Self> {
        Some(match req.get("action")?.as_str()? {
            "Rename" => Self::Rename,
            "Move" => Self::Move,
            "Restart" => Self::Restart,
            "StartService" => Self::StartService,
            "RestartService" => Self::RestartService,
            "ChangeService" => Self::ChangeService,
            "SessionMessage" => Self::SessionMessage,
            "CloseSession" => Self::CloseSession,
            "PlanRestart" => Self::PlanRestart,
            "CancelRestart" => Self::CancelRestart,
            "RefreshPolicies" => Self::RefreshPolicies,
            "SeriesRestart" => Self::SeriesRestart,
            "PurgeCache" => Self::PurgeCache,
            "ApplyMenu" => Self::Menu,
            "RestoreMenu" => Self::Restore,
            "UploadWapt" => Self::Upload,
            // Après accord, le contrôleur reconstitue ce formulaire minimal.
            // Ni la demande de confirmation ni la lecture LDAP ne sont des tickets.
            "Studio" if req["module"] == "Annuaire" && req["form"].as_object()?.len() == 1 => {
                match req["form"]["op"].as_str()? {
                    "userMove" => Self::UserMove,
                    "groupMove" => Self::GroupMove,
                    "accountHarden" => Self::AccountHarden,
                    "accountEnforceExpiry" => Self::AccountEnforceExpiry,
                    "directoryEdit" => Self::DirectoryEdit,
                    "accountDisable" => Self::AccountDisable,
                    "accountExpiry" => Self::AccountExpiry,
                    "accountForceChange" => Self::AccountForceChange,
                    "ouCreate" => Self::OuCreate,
                    "ouDelete" => Self::OuDelete,
                    "leafDelete" => Self::LeafDelete,
                    "accountEnable" => Self::AccountEnable,
                    "accountUnlock" => Self::AccountUnlock,
                    "groupCreate" => Self::GroupCreate,
                    "groupDelete" => Self::GroupDelete,
                    "groupAdd" => Self::GroupAdd,
                    "groupRemove" => Self::GroupRemove,
                    "passwordChange" => Self::PasswordChange,
                    "passwordReset" => Self::PasswordReset,
                    _ => return None,
                }
            }
            "Admin" => match req.get("op")?.as_str()? {
                "DeployConfirm" => Self::Deploy,
                "PermissionsApply" => Self::Rights,
                "ImagingConfirm" => Self::Imaging,
                "wake" => Self::Wake,
                "wuaScan" => Self::Scan,
                "removeHost" => Self::RemoveHost,
                "cancelTask" => Self::CancelTask,
                _ => return None,
            },
            _ => return None,
        })
    }
    fn group(self) -> &'static str {
        match self {
            Self::Rename
            | Self::Move
            | Self::UserMove
            | Self::GroupMove
            | Self::AccountHarden
            | Self::AccountEnforceExpiry
            | Self::DirectoryEdit
            | Self::AccountDisable
            | Self::AccountExpiry
            | Self::AccountForceChange
            | Self::OuCreate
            | Self::OuDelete
            | Self::LeafDelete
            | Self::AccountEnable
            | Self::AccountUnlock
            | Self::GroupCreate
            | Self::GroupDelete
            | Self::GroupAdd
            | Self::GroupRemove
            | Self::PasswordChange
            | Self::PasswordReset => "directory",
            Self::Deploy
            | Self::Imaging
            | Self::Rights
            | Self::Upload
            | Self::Wake
            | Self::Scan
            | Self::RemoveHost
            | Self::CancelTask => "server",
            Self::StartService
            | Self::RestartService
            | Self::Restart
            | Self::ChangeService
            | Self::SessionMessage
            | Self::CloseSession
            | Self::PlanRestart
            | Self::CancelRestart
            | Self::RefreshPolicies
            | Self::SeriesRestart
            | Self::PurgeCache => "remote",
            Self::Menu | Self::Restore => "local",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Rename => "Renommage",
            Self::Move => "Rangement OU",
            Self::UserMove => "Déplacement d’un utilisateur AD",
            Self::GroupMove => "Déplacement d’un groupe AD",
            Self::AccountHarden => "Renforcement des options du compte AD",
            Self::AccountEnforceExpiry => "Rétablissement de l’expiration du mot de passe AD",
            Self::DirectoryEdit => "Correction de fiche AD",
            Self::AccountDisable => "Désactivation de compte AD",
            Self::AccountExpiry => "Expiration du compte AD",
            Self::AccountForceChange => "Changement obligatoire du mot de passe AD",
            Self::OuCreate => "Création d’une unité AD",
            Self::LeafDelete => "Retrait définitif d’un objet AD",
            Self::OuDelete => "Annulation de création d’une unité AD",
            Self::AccountEnable => "Réactivation de compte AD",
            Self::GroupCreate => "Création de groupe AD",
            Self::GroupDelete => "Suppression de groupe AD",
            Self::GroupAdd => "Ajout à un groupe AD",
            Self::GroupRemove => "Retrait d’un groupe AD",
            Self::PasswordChange => "Changement du mot de passe AD",
            Self::PasswordReset => "Réinitialisation du mot de passe AD",
            Self::AccountUnlock => "Déverrouillage de compte utilisateur AD",
            Self::Deploy => "Actions WAPT",
            Self::Rights => "Droits et ACL",
            Self::Imaging => "Attente WADS",
            Self::Restart => "Redémarrage du poste",
            Self::StartService => "Démarrage du service",
            Self::RestartService => "Redémarrage du service",
            Self::ChangeService => "Service Windows du poste",
            Self::SessionMessage => "Message à une session",
            Self::CloseSession => "Fermeture d’une session",
            Self::PlanRestart => "Redémarrage annoncé",
            Self::CancelRestart => "Annulation d’un redémarrage",
            Self::RefreshPolicies => "Actualisation des stratégies",
            Self::SeriesRestart => "Relance d’un service en série",
            Self::PurgeCache => "Vidage du cache WAPT",
            Self::Wake => "Réveil du poste",
            Self::Scan => "Recherche Windows Update",
            Self::RemoveHost => "Retrait de la fiche WAPT",
            Self::CancelTask => "Annulation d’une tâche de l’agent",
            Self::Menu => "Mise à jour du menu",
            Self::Restore => "Restauration du menu",
            Self::Upload => "Publication du paquet",
        }
    }
    fn check(self) -> &'static str {
        match self {
            Self::Rename => {
                "Relire le nom et l’unité dans l’annuaire. Prévoir séparément le redémarrage."
            }
            Self::Move | Self::UserMove | Self::GroupMove => "Comparer l’unité effective à la destination attendue.",
            Self::DirectoryEdit | Self::AccountDisable | Self::AccountExpiry | Self::AccountForceChange | Self::AccountHarden | Self::AccountEnforceExpiry =>
                "Vérifier le reçu et la valeur sur la fiche après réplication avant toute autre intervention.",
            Self::LeafDelete => "Contrôler le journal et le parent sans renvoyer la suppression.",
            Self::OuCreate | Self::OuDelete => "Relire la branche parente pour contrôler l’unité.",
            Self::AccountEnable => "Relire la fiche dans l’annuaire et contrôler l’activation du compte.",
            Self::GroupCreate | Self::GroupDelete => "Relire le reçu et vérifier l’unité dans l’annuaire. Une absence peut aussi résulter des droits de lecture.",
            Self::GroupAdd | Self::GroupRemove => "Contrôler le lien direct sur les deux fiches avant toute nouvelle intervention.",
            Self::PasswordChange | Self::PasswordReset => "Consulter le reçu et la date sur la fiche. Une date seule ne prouve pas quelle opération a abouti.",
            Self::AccountUnlock => "Relire le verrouillage du compte utilisateur dans l’annuaire. Cette action ne déverrouille pas la session Windows.",
            Self::Deploy => "Consulter les tâches et le dernier inventaire des postes concernés.",
            Self::Rights => "Relire les droits et les périmètres dans WAPT.",
            Self::Imaging => "Relire les attentes WADS. Le démarrage PXE ou WinPE reste distinct.",
            Self::Restart => "Vérifier la dernière date de démarrage de Windows.",
            Self::StartService | Self::RestartService => {
                "Contrôler l’état du service et la dernière remontée de l’agent."
            }
            Self::ChangeService | Self::SeriesRestart => "Relire les services du poste avant toute nouvelle demande.",
            Self::SessionMessage | Self::CloseSession => "Relire les sessions ouvertes sur le poste.",
            Self::PlanRestart | Self::CancelRestart => "Vérifier la dernière date de démarrage de Windows après le délai.",
            Self::RefreshPolicies => "Relire les stratégies appliquées et leur date de traitement.",
            Self::PurgeCache => "Relire le cache du poste. Les paquets utiles sont repris par l’agent.",
            Self::Wake => "Tester la connexion du poste et relire son dernier contact WAPT.",
            Self::Scan => "Relire les correctifs du poste dans quelques minutes.",
            Self::RemoveHost => "Actualiser le parc et vérifier que la fiche n’y est plus.",
            Self::CancelTask => "Relire la file du poste. La même annulation n’est jamais renvoyée.",
            Self::Menu | Self::Restore => "Contrôler le menu au prochain lancement de la console.",
            Self::Upload => "Actualiser le dépôt et comparer le paquet et sa version.",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Outcome {
    Verified,
    Failed,
    Sent,
    Partial,
    Unknown,
    Unchanged,
}
impl Outcome {
    fn describe(self) -> (&'static str, &'static str) {
        match self {
            Self::Verified => ("verified", "Vérifié"),
            Self::Failed => ("failed", "Échec"),
            Self::Sent => ("sent", "Transmis"),
            Self::Partial => ("partial", "Partiel"),
            Self::Unknown => ("unknown", "Non confirmé"),
            Self::Unchanged => ("unchanged", "Inchangé"),
        }
    }
    fn needs_check(self) -> bool {
        matches!(
            self,
            Self::Sent | Self::Partial | Self::Unknown | Self::Failed
        )
    }
}

// Un retour OK du transport n'est pas une preuve d'installation.
// Construire uniquement des constats locaux à partir d'indicateurs et de compteurs.
fn deployment(d: &Value) -> Option<(Outcome, String)> {
    let count = d["count"].as_u64()?;
    let sent = d["sent"].as_u64()?;
    let failed = d["failed"].as_u64()?;
    let unknown = d["unknown"].as_u64()?;
    let skipped = d["skipped"].as_u64()?;
    if count == 0
        || sent
            .checked_add(failed)?
            .checked_add(unknown)?
            .checked_add(skipped)?
            != count
    {
        return None;
    }
    let state = if sent == count {
        Outcome::Sent
    } else if sent > 0 {
        Outcome::Partial
    } else {
        Outcome::Unknown
    };
    Some((state,format!("Acceptées {sent}/{count} · Échecs {failed} · Incertaines {unknown} · Sans envoi {skipped}")))
}
fn imaging(d: &Value) -> Option<(Outcome, String)> {
    let summary = &d["last"];
    let total = summary["total"].as_u64()?;
    let verified = summary["verified"].as_u64()?;
    let expected = match summary["mode"].as_str()? {
        "schedule" => "Mise en attente",
        "cancel" => "Annulation de l’attente",
        _ => return None,
    };
    if total == 0 || verified > total {
        return None;
    }
    let confirmed = d["confirmed"] == true && summary["confirmed"] == true && total == verified;
    let state = if confirmed {
        Outcome::Verified
    } else if verified > 0 {
        Outcome::Partial
    } else {
        Outcome::Unknown
    };
    let detail = if confirmed {
        "état relu"
    } else {
        "lot à contrôler"
    };
    Some((state, format!("{expected} · {verified}/{total} · {detail}")))
}
fn series(d: &Value) -> Option<(Outcome, String)> {
    let (done, failed, skipped) = (d["done"].as_u64()?, d["failed"].as_u64()?, d["skipped"].as_u64()?);
    let total = done.checked_add(failed)?.checked_add(skipped)?;
    let state = match (done, total) {
        (_, 0) => return None,
        (done, total) if done == total => Outcome::Verified,
        (0, _) => Outcome::Unknown,
        _ => Outcome::Partial,
    };
    Some((state, format!("Confirmés {done}/{total} · Échecs {failed} · Non touchés {skipped}")))
}
fn classify(op: Operation, data: Option<&Value>) -> (Outcome, String) {
    use Operation::*;
    use Outcome::*;
    let fallback = || {
        (
            Unknown,
            "Résultat incertain. Vérifier avant toute nouvelle demande.".to_string(),
        )
    };
    // Un échec dont l’effet est établi n’a pas de résultat à rechercher.
    match data.and_then(|v| v["effect"].as_str()) {
        Some("none") => return (Unchanged, "Arrêt avant l’envoi. Rien n’a changé.".into()),
        Some("refused") => return (Failed, "Demande refusée. Aucune modification.".into()),
        _ => (),
    }
    let Some(d) = data.filter(|v| v.is_object() && v["error"].is_null()) else {
        return fallback();
    };
    let (state, label) = match op {
        Deploy => return deployment(d).unwrap_or_else(fallback),
        Imaging => return imaging(d).unwrap_or_else(fallback),
        Rename if d["Partial"] == true && d["Confirmed"] == true => {
            (Partial, "Nom confirmé. Déplacement à contrôler.")
        }
        Rename if d["Partial"] == true => (
            Partial,
            "Accepté par Windows. Identité à contrôler dans l’annuaire.",
        ),
        Rename if d["Confirmed"] == true && d["Partial"] == false => (
            Verified,
            if d["Moved"] == true {
                "Nom et destination relus dans l’annuaire."
            } else {
                "Nom relu dans l’annuaire."
            },
        ),
        Move if d["Partial"] == true => (Partial, "Destination à contrôler dans l’annuaire."),
        Move if d["Moved"] == true && d["Confirmed"] != false => {
            (Verified, "Destination et identité relues dans l’annuaire.")
        }
        UserMove | GroupMove | DirectoryEdit | AccountDisable | AccountExpiry
        | AccountForceChange | AccountHarden | AccountEnforceExpiry | OuCreate | OuDelete
        | LeafDelete | AccountEnable | AccountUnlock | GroupCreate | GroupDelete | GroupAdd
        | GroupRemove | PasswordChange | PasswordReset => match (
            d["verified"].as_bool(),
            d["failed"].as_bool(),
        ) {
            (Some(true), Some(false)) if matches!(op, UserMove | GroupMove) => {
                (Verified, "Identité et unité de destination vérifiées.")
            }
            (Some(true), Some(false)) if op == LeafDelete => {
                (Verified, "Retrait non récursif et parent vérifiés.")
            }
            (Some(true), Some(false)) if op == OuDelete => (
                Verified,
                "Suppression de l’unité vide et identité du parent vérifiées.",
            ),
            (Some(true), Some(false)) if op == OuCreate => {
                (Verified, "Création et identité de l’unité vérifiées.")
            }
            (Some(true), Some(false))
                if matches!(
                    op,
                    DirectoryEdit
                        | AccountDisable
                        | AccountExpiry
                        | AccountForceChange
                        | AccountHarden
                        | AccountEnforceExpiry
                ) =>
            {
                (Verified, "Identité et valeur relues après modification.")
            }
            (Some(true), Some(false)) if op == GroupCreate => {
                (Verified, "Création et identité du groupe vérifiées.")
            }
            (Some(true), Some(false)) if op == GroupDelete => (
                Verified,
                "Suppression acceptée et absence du groupe vérifiée.",
            ),
            (Some(true), Some(false)) if matches!(op, GroupAdd | GroupRemove) => {
                (Verified, "Appartenance directe contrôlée dans l’annuaire.")
            }
            (Some(true), Some(false)) if matches!(op, PasswordChange | PasswordReset) => (
                Verified,
                "Opération acceptée par l’annuaire et état du compte relu.",
            ),
            (Some(true), Some(false)) if op == AccountEnable => {
                (Verified, "Activation du compte vérifiée dans l’annuaire.")
            }
            (Some(true), Some(false)) => (
                Verified,
                "Déverrouillage du compte vérifié dans l’annuaire.",
            ),
            (Some(false), Some(true)) => (
                Failed,
                "Erreur lors de l’intervention. Contrôler le compte avant toute nouvelle demande.",
            ),
            _ => return fallback(),
        },
        Rights if d["accounts"].is_array() && d["rights"].is_array() => {
            (Verified, "Droits relus et comparés après écriture.")
        }
        Restart
            if d["message"].as_str().is_some_and(|s| {
                s.starts_with("Retour réseau et redémarrage Windows confirmés.")
            }) =>
        {
            (Verified, "Retour réseau et démarrage Windows confirmés.")
        }
        Restart
            if d["message"]
                .as_str()
                .is_some_and(|s| s.starts_with("Demande de redémarrage envoyée.")) =>
        {
            (Sent, "Demande envoyée. Retour non vérifié.")
        }
        Restart if d["message"].is_string() => {
            (Unknown, "Suivi incomplet. Retour de Windows non confirmé.")
        }
        StartService | RestartService
            if matches!(
                d["message"].as_str(),
                Some(
                    "Le service WAPT est déjà démarré."
                        | "Service WAPT redémarré. Fonctionnement confirmé."
                        | "Service WAPT démarré. Fonctionnement confirmé."
                )
            ) =>
        {
            (Verified, "Service WAPT observé en fonctionnement.")
        }
        ChangeService if d["message"].is_string() => (Verified, "Changement d’état confirmé par le poste."),
        SessionMessage if d["message"].is_string() => (Sent, "Message transmis. Lecture non confirmée."),
        CloseSession if d["message"].is_string() => (Verified, "Session absente de la liste relue."),
        PlanRestart if d["message"].is_string() => (Sent, "Compte à rebours accepté. Retour du poste à vérifier."),
        CancelRestart if d["message"].is_string() => (Verified, "Aucun redémarrage n’attend plus sur le poste."),
        RefreshPolicies if d["verified"] == true => (Verified, "Nouveau traitement observé sur le poste."),
        RefreshPolicies if d["verified"] == false => (Sent, "Demande acceptée. Traitement non observé."),
        SeriesRestart => return series(d).unwrap_or_else(fallback),
        PurgeCache if d["complete"] == true && d["left"]["count"] == 0 => {
            (Verified, "Cache vidé et volume relu.")
        }
        PurgeCache if d["removed"].is_u64() => {
            (Partial, "Paquets supprimés en partie. Cache à relire.")
        }
        // La réponse du serveur ne prouve que la transmission.
        CancelTask if d["sent"] == true && d["verified"] == true => {
            (Verified, "Annulation relue dans la file de l’agent.")
        }
        Wake | Scan | CancelTask if d["sent"] == true => {
            (Sent, "Demande acceptée par WAPT. Résultat à vérifier.")
        }
        RemoveHost if d["sent"] == true && d["verified"] == true => {
            (Verified, "Retrait accepté et absence de la fiche relue.")
        }
        Menu | Restore if d["applied"] == true && d["changed"] == true => {
            (Verified, "Configuration locale mise à jour et sauvegardée.")
        }
        Menu | Restore if d["applied"] == false && d["changed"] == false => {
            (Unchanged, "Aucun changement du menu local.")
        }
        Upload
            if d["message"]
                .as_str()
                .is_some_and(|s| s.starts_with("Publication terminée par le client WAPT.")) =>
        {
            (Sent, "Publication terminée côté client. Dépôt à vérifier.")
        }
        _ => return fallback(),
    };
    (state, label.into())
}

pub struct Ticket {
    op: Operation,
    date: OffsetDateTime,
    started: Instant,
}
struct Receipt {
    id: u64,
    op: Operation,
    at: i64,
    stamp: String,
    ms: u128,
    outcome: Outcome,
    detail: String,
    reviewed: bool,
}
impl Receipt {
    fn pending(&self) -> bool {
        self.outcome.needs_check() && !self.reviewed
    }
    fn review_label(&self) -> &'static str {
        if self.reviewed {
            "Revu"
        } else if self.pending() {
            "À revoir"
        } else {
            "—"
        }
    }
}
#[derive(Default)]
pub struct Book {
    items: VecDeque<Receipt>,
    sequence: u64,
    page: usize,
    status: String,
    area: String,
    pub journal: journal::Journal,
}

impl Book {
    pub fn begin(&mut self, req: &Value) -> Option<Ticket> {
        let op = Operation::new(req)?;
        Some(Ticket {
            op,
            started: Instant::now(),
            date: OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc()),
        })
    }
    pub fn finish(&mut self, ticket: Ticket, data: Option<&Value>) {
        let ms = ticket.started.elapsed().as_millis();
        let (outcome, detail) = classify(ticket.op, data);
        let at = ticket.date;
        let stamp = format!(
            "{:02}/{:02}/{:04} {:02}:{:02}:{:02} {}",
            at.day(),
            u8::from(at.month()),
            at.year(),
            at.hour(),
            at.minute(),
            at.second(),
            at.offset()
        );
        self.sequence = self.sequence.saturating_add(1);
        if self.items.len() >= MAX_ENTRIES {
            self.items.pop_back();
        }
        self.items.push_front(Receipt {
            id: self.sequence,
            op: ticket.op,
            at: at.unix_timestamp(),
            stamp,
            ms,
            outcome,
            detail,
            reviewed: false,
        });
        self.page = 0;
    }
    fn allows(&self, r: &Receipt) -> bool {
        (self.area.is_empty() || r.op.group() == self.area)
            && match self.status.as_str() {
                "" => true,
                "pending" => r.pending(),
                "reviewed" => r.reviewed,
                v => v == r.outcome.describe().0,
            }
    }
    fn export(&self) -> String {
        let mut out=String::from("WAPTEXT · Suivi des opérations · Session courante · Toutes pages du filtre\r\nUne revue humaine ne modifie pas le constat technique.\r\nN°\tDébut (décalage UTC)\tDurée (ms)\tOpération\tRésultat\tConstat\tRevue\tVérification\r\n");
        for r in self.items.iter().filter(|r| self.allows(r)) {
            let _ = write!(
                out,
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\r\n",
                r.id,
                r.stamp,
                r.ms,
                r.op.label(),
                r.outcome.describe().1,
                r.detail,
                r.review_label(),
                r.op.check()
            );
        }
        out
    }
    pub fn run(&mut self, input: &Value) -> Result<Value, String> {
        let val = |key: &str| input[key].as_str().unwrap_or_default();
        let mut out = json!({});
        match val("op") {
            "open" => {}
            op if op.starts_with("journal") || op == "cancelJournal" => {
                if let Some(text) = self.journal.run(input)? {
                    out["export"] = Value::String(text);
                }
            }
            "previous" => self.page = self.page.saturating_sub(1),
            "next" => self.page = self.page.saturating_add(1),
            "filter" => {
                let (area, status) = (val("area"), val("status"));
                if !AREAS.iter().any(|(v, _)| *v == area)
                    || !STATES.iter().any(|(v, _)| *v == status)
                {
                    return Err("Filtre inconnu.".into());
                }
                self.area = area.into();
                self.status = status.into();
                self.page = 0;
            }
            "all" | "pending" => {
                self.area.clear();
                self.status = if val("op") == "pending" {
                    "pending".into()
                } else {
                    String::new()
                };
                self.page = 0;
            }
            "reviewed" | "reopen" => {
                let id = val("key").parse::<u64>().map_err(|_| "Reçu invalide.")?;
                let item = self
                    .items
                    .iter_mut()
                    .find(|r| r.id == id && r.outcome.needs_check())
                    .ok_or("Reçu absent ou sans revue en attente.")?;
                item.reviewed = val("op") == "reviewed";
            }
            "export" => {
                if !self.items.iter().any(|r| self.allows(r)) {
                    return Err("Aucun reçu pour ce filtre.".into());
                }
                out["export"] = Value::String(self.export());
            }
            _ => return Err("Commande de revue inconnue.".into()),
        }
        out["html"] = Value::String(self.render());
        Ok(out)
    }
}

const AREAS: &[(&str, &str)] = &[
    ("", "Tous les domaines"),
    ("directory", "Annuaire"),
    ("server", "Serveur WAPT"),
    ("remote", "Postes et service"),
    ("local", "Menu local"),
];
const STATES: &[(&str, &str)] = &[
    ("", "Tous les états"),
    ("pending", "À revoir"),
    ("reviewed", "Revus"),
    ("verified", "Vérifiés"),
    ("failed", "Échecs"),
    ("sent", "Transmis"),
    ("partial", "Partiels"),
    ("unknown", "Non confirmés"),
    ("unchanged", "Inchangés"),
];
fn select(html: &mut String, key: &str, title: &str, options: &[(&str, &str)], value: &str) {
    let _ = write!(
        html,
        r#"<label class="field fill"><span>{title}</span><select name="{key}">"#
    );
    for &(k, label) in options {
        let _ = write!(
            html,
            r#"<option value="{k}"{}>{label}</option>"#,
            if k == value { " selected" } else { "" }
        );
    }
    html.push_str("</select></label>");
}

impl Book {
    fn render(&mut self) -> String {
        let count = self.items.iter().filter(|r| self.allows(r)).count();
        let pages = count.div_ceil(PAGE).max(1);
        self.page = self.page.min(pages - 1);
        let mut html = String::from(
            r#"<div class="stack"><section class="card tint"><div class="between"><h3>Opérations de cette session</h3><button type="button" class="soft" data-op="pending">Voir les contrôles en attente</button></div><div class="ws-grid">"#,
        );
        for (n, title) in [
            (self.items.len(), "Reçus conservés"),
            (
                self.items
                    .iter()
                    .filter(|r| r.outcome == Outcome::Verified)
                    .count(),
                "Résultats vérifiés",
            ),
            (
                self.items.iter().filter(|r| r.pending()).count(),
                "À revoir",
            ),
            (
                self.items.iter().filter(|r| r.reviewed).count(),
                "Revus manuellement",
            ),
        ] {
            let _ = write!(
                html,
                r#"<div class="ws-metric"><strong>{n}</strong><span>{title}</span></div>"#
            );
        }
        let _ = write!(
            html,
            r#"</div><p>Les {MAX_ENTRIES} derniers reçus de cette session restent en mémoire, sans nom de poste ni de compte. Marquer une revue ne modifie pas le résultat et ne relance aucune opération.</p></section>
        <section class="card"><div class="between"><h3>Reçus de cette session · {count}</h3>"#
        );
        if count > 0 {
            html.push_str(r#"<button type="button" class="gradient" data-op="export">Enregistrer le bilan</button>"#)
        }
        html.push_str(r#"</div><form class="ws-row">"#);
        select(&mut html, "area", "Domaine", AREAS, &self.area);
        select(&mut html, "status", "État ou revue", STATES, &self.status);
        html.push_str(r#"<button type="button" class="soft" data-op="filter">Appliquer</button><button type="button" class="link" data-op="all">Tout afficher</button></form>"#);
        if self.items.is_empty() {
            html.push_str(r#"<p class="note">Aucune intervention dans cette session. Les renommages, rangements, réactivations et déverrouillages de comptes AD, opérations WAPT, redémarrages et modifications du menu apparaîtront ici. Les consultations et les simulations restent hors du journal.</p>"#);
        } else if count == 0 {
            html.push_str(r#"<p class="note">Aucun reçu ne correspond à ces filtres.</p>"#);
        } else {
            if pages > 1 {
                html.push_str(r#"<div class="ws-row">"#);
                if self.page > 0 {
                    html.push_str(r#"<button type="button" class="outline" data-op="previous">Précédente</button>"#)
                }
                let _ = write!(html, "<span>Page {} sur {pages}</span>", self.page + 1);
                if self.page + 1 < pages {
                    html.push_str(
                        r#"<button type="button" class="outline" data-op="next">Suivante</button>"#,
                    )
                }
                html.push_str("</div>");
            }
            html.push_str(r#"<div class="ws-scroll"><table><thead><tr><th>N°</th><th>Début</th><th>Durée</th><th>Opération</th><th>État</th><th>Constat et contrôle</th><th>Revue</th></tr></thead><tbody>"#);
            for r in self
                .items
                .iter()
                .filter(|r| self.allows(r))
                .skip(self.page * PAGE)
                .take(PAGE)
            {
                let _ = write!(
                    html,
                    r#"<tr><td>{}</td><td>{}</td><td>{} ms</td><td>{}</td><td><span class="tag">{}</span></td><td><details><summary>{}</summary><p>{}</p></details></td><td>"#,
                    r.id,
                    crate::formats::at(&json!(r.at)),
                    r.ms,
                    r.op.label(),
                    r.outcome.describe().1,
                    r.detail,
                    r.op.check()
                );
                if r.outcome.needs_check() {
                    let (op, label) = if r.reviewed {
                        ("reopen", "Revu · rouvrir")
                    } else {
                        ("reviewed", "Marquer comme revu")
                    };
                    let _ = write!(
                        html,
                        r#"<button type="button" class="outline" data-op="{op}" data-key="{}">{label}</button>"#,
                        r.id
                    );
                } else {
                    html.push('–')
                }
                html.push_str("</td></tr>");
            }
            html.push_str("</tbody></table></div>");
        }
        html.push_str("</section>");
        html.push_str(&self.journal.render());
        html.push_str("</div>");
        html
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const PRIVATE: &str = "demo-private-<script>";
    fn record(b: &mut Book, req: Value, reply: Option<Value>) {
        let t = b.begin(&req).expect("intervention reconnue");
        b.finish(t, reply.as_ref());
    }
    #[test]
    fn group_move_receipts_do_not_assume_a_group_type() {
        let mut b = Book::default();
        record(
            &mut b,
            json!({"action":"Studio","module":"Annuaire","form":{"op":"groupMove"}}),
            Some(json!({"verified":true,"failed":false})),
        );
        for result in [b.render(), b.export()] {
            assert!(result.contains("Déplacement d’un groupe AD"));
            assert!(!result.contains("distribution"));
        }
    }
    #[test]
    fn annuaire_edit_receipts_exclude_previews_and_doubtful_success() {
        for (prepare, op) in crate::directory::account_edit::ACTIONS {
            let req =
                |verb: &str| json!({"action":"Studio","module":"Annuaire","form":{"op":verb}});
            assert!(Operation::new(&req(prepare)).is_none());
            let operation = Operation::new(&req(op)).unwrap();
            assert_eq!(operation.group(), "directory");
            for (verified, failed, expected) in [
                (true, false, Outcome::Verified),
                (false, true, Outcome::Failed),
                (false, false, Outcome::Unknown),
                (true, true, Outcome::Unknown),
            ] {
                let reply = json!({"verified":verified,"failed":failed,"message":PRIVATE});
                let (outcome, text) = classify(operation, Some(&reply));
                assert_eq!(outcome, expected);
                assert!(!text.contains(PRIVATE));
            }
        }
    }
    #[test]
    fn only_known_writes_are_receipted() {
        let mut b = Book::default();
        for v in [
            json!({"action":"Decision"}),
            json!({"action":"FindName"}),
            json!({"action":"Api","op":"DeployConfirm"}),
            json!({"action":"Admin","op":"Deploy"}),
            json!({"action":"Admin","op":"ImagingPrepare"}),
            json!({"action":"Admin","op":"PermissionsPreview"}),
            json!({"action":"Service"}),
            json!({"action":"SaveAccount"}),
            json!({"action":"DirectoryBrowse","op":"detail"}),
            json!({"action":"DirectoryRecover","operation":"accountUnlock"}),
            json!({"action":"Studio","module":"Annuaire","form":{"op":"detail"}}),
            json!({"action":"Studio","module":"Annuaire","form":{"op":"compareA"}}),
            json!({"action":"Studio","module":"Annuaire","form":{"op":"observed","key":PRIVATE}}),
            json!({"action":"Studio","module":"Annuaire","form":{"op":"accountEnable","dn":PRIVATE}}),
            json!({"action":"Studio","module":"Operations","form":{"op":"accountUnlock"}}),
        ] {
            assert!(b.begin(&v).is_none());
        }
        let empty = b.run(&json!({"op":"open"})).unwrap();
        assert!(empty["html"]
            .as_str()
            .unwrap()
            .contains("Aucune intervention"));
        for action in [
            "Rename",
            "Move",
            "StartService",
            "RestartService",
            "Restart",
            "ChangeService",
            "SessionMessage",
            "CloseSession",
            "PlanRestart",
            "CancelRestart",
            "RefreshPolicies",
            "SeriesRestart",
            "ApplyMenu",
            "RestoreMenu",
            "UploadWapt",
        ] {
            record(
                &mut b,
                json!({"action":action,"target":PRIVATE,"password":PRIVATE}),
                None,
            );
        }
        assert_eq!(b.items.len(), 15);
        assert!(b.items.iter().all(|r| r.outcome == Outcome::Unknown));
    }
    #[test]
    fn les_gestes_sur_un_poste_gardent_leur_doute() {
        let told = json!({"message":PRIVATE});
        for (op, data, expected) in [
            (Operation::ChangeService, told.clone(), Outcome::Verified),
            (Operation::CloseSession, told.clone(), Outcome::Verified),
            (Operation::SessionMessage, told.clone(), Outcome::Sent),
            (Operation::PlanRestart, told.clone(), Outcome::Sent),
            (Operation::CancelRestart, told.clone(), Outcome::Verified),
            (Operation::ChangeService, json!({"effect":"partial"}), Outcome::Unknown),
            (Operation::CloseSession, json!({"effect":"uncertain"}), Outcome::Unknown),
            (Operation::CloseSession, json!({"effect":"refused"}), Outcome::Failed),
            (Operation::RefreshPolicies, json!({"verified":true,"message":PRIVATE}), Outcome::Verified),
            (Operation::RefreshPolicies, json!({"verified":false,"message":PRIVATE}), Outcome::Sent),
            (Operation::SeriesRestart, json!({"done":3,"failed":0,"skipped":0}), Outcome::Verified),
            (Operation::SeriesRestart, json!({"done":1,"failed":1,"skipped":2}), Outcome::Partial),
            (Operation::SeriesRestart, json!({"done":0,"failed":1,"skipped":2}), Outcome::Unknown),
            (Operation::SeriesRestart, json!({"done":0,"failed":0,"skipped":0}), Outcome::Unknown),
        ] {
            let (outcome, detail) = classify(op, Some(&data));
            assert_eq!(outcome, expected, "{data}");
            assert!(!detail.contains(PRIVATE), "{detail}");
        }
        // Windows répond aussi bien « annulé » que « rien n’était prévu » : le reçu ne tranche pas.
        assert_eq!(classify(Operation::CancelRestart, Some(&told)).1, "Aucun redémarrage n’attend plus sur le poste.");
    }
    #[test]
    fn account_receipts_use_the_final_card_check_and_never_export_identity() {
        let mut studio = crate::studio::Studio::default();
        let request = |form: Value| {
            json!({"action":"Studio","module":"Annuaire","revision":2,
            "selected":[],"form":form})
        };
        for (operation, mode, expected) in [
            ("accountEnable", "verified", Outcome::Verified),
            ("accountUnlock", "verified", Outcome::Verified),
            ("accountUnlock", "denied", Outcome::Failed),
            ("accountUnlock", "interrupted", Outcome::Unknown),
            ("accountEnable", "uncertain", Outcome::Unknown),
            ("accountUnlock", "reread", Outcome::Unknown),
        ] {
            let enable = operation == "accountEnable";
            let mut row = json!({"kind":"user","id":"11111111-2222-4333-8444-555555555555",
                "name":PRIVATE,"account":"compte-test","dn":"CN=Fictif,DC=example,DC=test",
                "enabled":!enable,"flags":if enable {514} else {512},
                "locked":true,"lockout":"7777"});
            for form in [
                json!({"op":"list","kind":"user"}),
                json!({"op":"peek","key":"0"}),
                json!({"op":"detail"}),
            ] {
                let req = request(form);
                assert!(studio.book.begin(&req).is_none());
                studio
                    .run(&req, &[], 2, &mut |q| {
                        assert_eq!(q["action"], "DirectoryBrowse");
                        Ok(json!({"op":q["op"],"base":q["base"],"rows":[row]}))
                    })
                    .unwrap();
            }
            let req = request(json!({"op":operation}));
            let native = studio.recovery_request(&req, 2, 0).unwrap();
            let ticket = studio.book.begin(&req).unwrap();
            let result = studio
                .run(&req, &[], 2, &mut |q| {
                    if q["action"] == "DirectoryRecover" {
                        assert_eq!(q, &native);
                        return match mode {
                            "denied" => {
                                Ok(json!({"verified":false,"refused":true,"message":PRIVATE}))
                            }
                            "interrupted" => Err(PRIVATE.into()),
                            "uncertain" => Ok(json!({"verified":false,"message":PRIVATE})),
                            _ => Ok(json!({"verified":true,"message":PRIVATE})),
                        };
                    }
                    assert_eq!(q["op"], "detail");
                    if mode == "reread" {
                        return Err(PRIVATE.into());
                    }
                    assert_eq!(mode, "verified");
                    row["enabled"] = json!(true);
                    row["flags"] = json!(512);
                    row["locked"] = json!(false);
                    row["lockout"] = json!("0");
                    Ok(json!({"op":"detail","rows":[row]}))
                })
                .unwrap();
            studio.book.finish(ticket, Some(&result));
            let receipt = &studio.book.items[0];
            assert_eq!(receipt.outcome, expected, "{mode}");
            assert_eq!(receipt.pending(), expected != Outcome::Verified);
            assert_eq!(receipt.op.group(), "directory");
        }
        let b = &mut studio.book;
        let projection = b.run(&json!({"op":"export"})).unwrap();
        let text = projection.to_string();
        assert!(text.contains("Réactivation de compte AD"));
        assert!(text.contains("Déverrouillage de compte utilisateur AD"));
        for marker in ["demo-private", "compte-test", "CN=Fictif", "11111111-2222"] {
            assert!(!text.contains(marker));
        }
        b.run(&json!({"op":"filter","area":"directory","status":"failed"}))
            .unwrap();
        let filtered = b.export();
        assert!(filtered.contains("Échec") && !filtered.contains("Réactivation de compte AD"));
    }

    #[test]
    fn inconsistent_recovery_receipts_cannot_confirm_success() {
        let b = &mut Book::default();
        for data in [
            None,
            Some(json!({"verified":true,"failed":true})),
            Some(json!({"verified":"oui","failed":false})),
            Some(json!({"verified":true,"failed":false,"error":PRIVATE})),
        ] {
            record(
                b,
                json!({"action":"Studio","module":"Annuaire","form":{"op":"accountUnlock"}}),
                data,
            );
            assert_eq!(b.items[0].outcome, Outcome::Unknown);
            assert!(b.items[0].pending());
        }
    }
    #[test]
    fn review_never_changes_the_original_receipt_and_drops_payloads() {
        let mut b = Book::default();
        record(
            &mut b,
            json!({"action":"Rename","target":PRIVATE}),
            Some(
                json!({"NewName":PRIVATE,"Partial":true,"Confirmed":true,"Moved":false,"message":PRIVATE}),
            ),
        );
        record(
            &mut b,
            json!({"action":"Move","target":PRIVATE}),
            Some(json!({"Moved":true,"TargetDN":PRIVATE})),
        );
        record(
            &mut b,
            json!({"action":"Admin","op":"PermissionsApply","token":PRIVATE}),
            Some(json!({"accounts":[PRIVATE],"rights":[PRIVATE],"message":PRIVATE})),
        );
        let v = b.run(&json!({"op":"export"})).unwrap();
        assert_eq!(b.items[0].outcome, Outcome::Verified);
        assert_eq!(b.items[1].outcome, Outcome::Verified);
        assert_eq!(b.items[2].outcome, Outcome::Partial);
        assert!(!v.to_string().contains(PRIVATE));
        let v = b.run(&json!({"op":"pending"})).unwrap();
        assert!(v["html"]
            .as_str()
            .unwrap()
            .contains("Déplacement à contrôler"));
        b.run(&json!({"op":"reviewed","key":"1"})).unwrap();
        assert_eq!(b.items[2].outcome, Outcome::Partial);
        assert!(b.run(&json!({"op":"export"})).is_err());
        b.run(&json!({"op":"reopen","key":"1"})).unwrap();
        let v = b.run(&json!({"op":"export"})).unwrap();
        let text = v["export"].as_str().unwrap();
        assert!(text.contains("Partiel") && !text.contains("Rangement OU"));
        assert!(b.run(&json!({"op":"restart","key":"1"})).is_err());
        assert!(b.run(&json!({"op":"reviewed","key":"2"})).is_err());
    }
    #[test]
    fn distinguish_acceptance_from_completion_and_inconsistent_totals() {
        let mut b = Book::default();
        let req = json!({"action":"Admin","op":"DeployConfirm"});
        for (total, sent, unknown, state) in [
            (25, 25, 0, Outcome::Sent),
            (25, 22, 3, Outcome::Partial),
            (25, 0, 25, Outcome::Unknown),
            (25, 25, 1, Outcome::Unknown),
            (u64::MAX, u64::MAX, 1, Outcome::Unknown),
        ] {
            record(
                &mut b,
                req.clone(),
                Some(
                    json!({"count":total,"sent":sent,"failed":0,"unknown":unknown,"skipped":0,"rows":[PRIVATE],"package":PRIVATE}),
                ),
            );
            assert_eq!(b.items[0].outcome, state);
        }
        let req = json!({"action":"Admin","op":"ImagingConfirm"});
        for (total, verified, ack, state) in [
            (10, 10, true, Outcome::Verified),
            (10, 9, false, Outcome::Partial),
            (10, 10, false, Outcome::Partial),
            (0, 0, true, Outcome::Unknown),
        ] {
            record(
                &mut b,
                req.clone(),
                Some(
                    json!({"last":{"mode":"schedule","total":total,"verified":verified,"confirmed":ack},"confirmed":ack,"targets":[PRIVATE]}),
                ),
            );
            assert_eq!(b.items[0].outcome, state);
        }
        let v = b
            .run(&json!({"op":"filter","status":"sent","area":"server"}))
            .unwrap();
        assert!(!v.to_string().contains(PRIVATE));
        assert!(v["html"].as_str().unwrap().contains("Acceptées 25/25"));
    }
    #[test]
    fn local_operations_and_remote_restart_do_not_overstate_success() {
        for (op, data, want) in [
            (
                Operation::Menu,
                json!({"applied":false,"changed":false}),
                Outcome::Unchanged,
            ),
            (
                Operation::Restore,
                json!({"applied":true,"changed":true,"backup":PRIVATE}),
                Outcome::Verified,
            ),
            (
                Operation::Restart,
                json!({"message":"Demande de redémarrage envoyée. Retour non vérifié."}),
                Outcome::Sent,
            ),
            (
                Operation::Restart,
                json!({"message":"Retour réseau et redémarrage Windows confirmés. Dernier démarrage le …"}),
                Outcome::Verified,
            ),
            (
                Operation::Restart,
                json!({"message":PRIVATE}),
                Outcome::Unknown,
            ),
            (
                Operation::StartService,
                json!({"message":"Le service WAPT est déjà démarré."}),
                Outcome::Verified,
            ),
            (
                Operation::Move,
                json!({"Moved":true,"Partial":true}),
                Outcome::Partial,
            ),
            (
                Operation::Rename,
                json!({"Confirmed":false,"Partial":true}),
                Outcome::Partial,
            ),
            (
                Operation::Upload,
                json!({"error":PRIVATE}),
                Outcome::Unknown,
            ),
        ] {
            let (actual, detail) = classify(op, Some(&data));
            assert_eq!(actual, want);
            assert!(!detail.contains(PRIVATE))
        }
    }
    #[test]
    fn un_echec_sans_envoi_ne_demande_aucune_verification() {
        for (effect, want, review) in [
            ("none", Outcome::Unchanged, false),
            ("refused", Outcome::Failed, true),
            ("partial", Outcome::Unknown, true),
            ("uncertain", Outcome::Unknown, true),
        ] {
            for op in [Operation::Move, Operation::UserMove, Operation::Rights] {
                let reply = json!({"ok":false,"error":PRIVATE,"effect":effect});
                let (actual, detail) = classify(op, Some(&reply));
                assert_eq!(actual, want, "{effect}");
                assert_eq!(actual.needs_check(), review, "{effect}");
                assert!(!detail.contains(PRIVATE));
            }
        }
        // Sans état connu, le doute reste entier.
        assert_eq!(classify(Operation::Move, None).0, Outcome::Unknown);
    }
    #[test]
    fn receipts_bounded_and_paginated_export_all_filtered_pages() {
        let mut b = Book::default();
        for _ in 0..MAX_ENTRIES + 1 {
            record(&mut b, json!({"action":"Move"}), None);
        }
        assert_eq!(b.items.len(), MAX_ENTRIES);
        assert!(b.run(&json!({"op":"reviewed","key":"1"})).is_err());
        let next = b.run(&json!({"op":"next"})).unwrap();
        assert!(next["html"].as_str().unwrap().contains("Page 2 sur"));
        assert_eq!(b.export().matches("Rangement OU").count(), MAX_ENTRIES);
    }
}
