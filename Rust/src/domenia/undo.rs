//! Action inverse d’un reçu vérifié. Les objets et la valeur actuelle sont relus, puis la
//! demande passe par l’aperçu ordinaire. Aucun envoi ici : la confirmation reste à faire.
use super::*;
use crate::{directory::account_edit as edits, studio::escape as e};

const CHANGED: &str = "La fiche a changé depuis. L’inverse n’est plus sûr.";
const HOUR: &str = "L’échéance d’avant portait une heure précise. La rétablir ici la déplacerait. Saisissez la date voulue sur la fiche.";
const PAST: &str = "L’échéance d’avant est déjà passée. La rétablir couperait l’accès. Saisissez la date voulue sur la fiche.";
const UNIT: &str = "L’unité d’origine n’est plus à sa place ou a changé d’identité. L’inverse n’est plus sûr.";
const MANAGER: &str = "Le responsable d’avant n’est plus retrouvé à son emplacement. Désignez-le sur la fiche.";

pub(super) struct Undoing {
    operation: &'static str,
    receipt: Value,
}

/// Interrupteur d’une opération, quand il ne porte pas son nom.
fn feature(op: &str) -> &str {
    const OTHER: [(&str, &str); 3] =
        [("accountEnable", "enableAccount"), ("Move", "move"), ("Rename", "rename")];
    OTHER.iter().find(|(name, _)| *name == op).map_or(op, |(_, key)| key)
}
fn exact<'a>(rows: &'a [Value], warning: &str, dn: &str) -> Option<&'a Value> {
    let mut same = rows.iter().filter(|r| field(r, "dn").eq_ignore_ascii_case(dn));
    let one = same.next()?;
    (warning.is_empty() && same.next().is_none()).then_some(one)
}
/// Identifiant Windows de l’ancien responsable, relu à l’endroit que gardait la fiche.
fn manager(dn: &str, read: &mut Read) -> Result<String, String> {
    let (name, parent) = relations::target(dn).ok_or(MANAGER)?;
    let request = json!({"action":"DirectoryBrowse","op":"list","base":parent,"kind":"user",
        "query":name,"prefix":false,"recursive":false});
    let (found, warning) = rows(read(&request)?, "list", parent)?;
    let account = exact(&found, &warning, dn).map(|r| field(r, "account").to_owned());
    account.filter(|a| !a.is_empty()).ok_or_else(|| MANAGER.into())
}
/// Le compte réactivé est-il resté tel que l’écriture l’a laissé ?
fn enabled_as_left(object: &Value, row: &Value) -> bool {
    ["id", "kind", "dn", "account", "name"].iter().all(|k| object[*k] == row[*k])
        && object["flags"].as_u64().map(|n| n & !2) == row["flags"].as_u64()
        && row["flags"].is_u64()
}

impl State {
    /// Interrupteur de l’action que ce reçu proposerait.
    pub(crate) fn undo_feature(&self, key: &str) -> Option<&str> {
        let record = self.records.get(key.parse::<usize>().ok()?)?;
        record["undo"]["operation"].as_str().map(feature)
    }

    pub(super) fn undo_record(&mut self, saved: &Value, read: &mut Read) -> Data {
        let kept = read(&json!({"action":"DirectoryRecords","op":"undo","token":saved["token"]}))?;
        let request = &kept["request"];
        let op = crate::directory::undo::inverse(field(request, "operation"))
            .and_then(Result::ok)
            .ok_or(STALE)?;
        let object = &request["object"];
        // L’unité d’origine se retrouve dans l’arbre, avec la même identité.
        let origin = if request["destination"].is_object() {
            let from = crate::directory::split_dn(field(object, "dn")).ok_or(STALE)?.1;
            let entry = json!({"request":{"base":from},"baseId":kept["originId"]});
            self.saved_branch(&entry, read).map_err(|_| UNIT)?
        } else {
            0
        };
        self.identify(field(object, "kind"), &object["id"], read)?;
        self.details(read)?;
        if ["Move", "Rename"].contains(&op) {
            // Le poste se renomme et se range sur ses propres écrans, avec leur aperçu.
            let row = self.detail.as_ref().ok_or(STALE)?;
            if !workspace::machine_matches(saved, row) {
                return Ok(json!({"message":CHANGED,"verified":false}));
            }
            let from = crate::directory::split_dn(field(object, "dn")).ok_or(STALE)?.1;
            let machine = if saved["operation"] == "Rename" {
                json!({"action":"FindName","target":saved["name"],"newName":object["name"]})
            } else {
                json!({"action":"FindOU","target":saved["name"],"siteDN":from,
                    "site":crate::directory::unit_site(from).ok_or(UNIT)?})
            };
            return Ok(json!({"message":"Poste relu. Vérifiez l’aperçu avant de confirmer.","machineUndo":machine}));
        }
        // La fiche est ouverte. Un refus la laisse à l’écran avec sa raison.
        if let Err(reason) = self.prepare_inverse(op, request, origin, read) {
            self.edit_plan = None;
            self.membership = None;
            return Ok(json!({"message":reason,"verified":false}));
        }
        self.undoing = Some(Undoing { operation: op, receipt: saved["time"].clone() });
        Ok(json!({"message":"Action inverse prête. Rien n’est envoyé avant votre confirmation."}))
    }

    fn prepare_inverse(
        &mut self,
        op: &str,
        request: &Value,
        origin: usize,
        read: &mut Read,
    ) -> Result<(), String> {
        let object = &request["object"];
        let row = self.detail.as_ref().ok_or(STALE)?;
        if request["action"] == "DirectoryMembership" {
            let id = &request["group"]["id"];
            let found = read(&json!({"action":"DirectoryBrowse","op":"identity","kind":"group","id":id}))?;
            let (groups, warning) = rows(found, "list", "")?;
            let group = exact(&groups, &warning, field(&request["group"], "dn"))
                .filter(|g| g["id"] == *id && ["name", "account"].iter().all(|k| g[*k] == request["group"][*k]))
                .ok_or(CHANGED)?;
            if ["dn", "name", "account"].iter().any(|k| object[*k] != row[*k]) {
                return Err(CHANGED.into());
            }
            self.draft_link(group, false, read)?;
            // Le lien trouvé décide du geste. Un autre geste veut dire que le lien a changé.
            let ready = self.membership.as_ref().is_some_and(|d| d["operation"] == op);
            return ready.then_some(()).ok_or_else(|| CHANGED.into());
        }
        if request["operation"] == "accountEnable" {
            if !enabled_as_left(object, row) {
                return Err(CHANGED.into());
            }
        } else if !edits::still(request, row) {
            return Err(CHANGED.into());
        }
        if op == "accountEnable" {
            // Ce geste n’a pas d’aperçu. Sa confirmation montre l’avant et l’après.
            return account_edit::obstacle(op, row).map_or(Ok(()), |reason| Err(reason.into()));
        }
        let before = field(&request["snapshot"], "before");
        let mut form = json!({"op":match op {
            "accountDisable" => "prepareAccountDisable",
            "accountExpiry" => "prepareAccountExpiry",
            "directoryEdit" => "prepareDirectoryEdit",
            "userMove" => "prepareUserMove",
            "groupMove" => "prepareGroupMove",
            _ => return Err(STALE.into()),
        }});
        let person = matches!(field(request, "field"), "manager" | "managedBy") && !before.is_empty();
        match op {
            "accountExpiry" if matches!(before, "0" | "9223372036854775807") => {
                form["clear"] = json!("1");
            }
            "accountExpiry" => {
                let day = edits::last_day(before).ok_or(HOUR)?;
                edits::expiry(&day, crate::clock::utc()).map_err(|_| PAST)?;
                form["value"] = json!(day);
            }
            "directoryEdit" => {
                form["field"] = request["field"].clone();
                if before.is_empty() {
                    form["clear"] = json!("1");
                } else {
                    form["value"] = json!(if person { manager(before, read)? } else { before.to_owned() });
                }
            }
            "userMove" | "groupMove" => {
                form["destination"] = json!(origin.to_string());
                // Un renommage fait pendant le déplacement se défait avec lui.
                if op == "userMove" && !field(request, "value").is_empty() {
                    form["value"] = object["name"].clone();
                }
            }
            _ => (),
        }
        self.prepare_edit(&form, read)?;
        // L’aperçu vient de relire le contrôleur d’écriture : même valeur de départ, même cible.
        let ready = self.edit_plan.as_ref().map(account_edit::Draft::request).ok_or(STALE)?;
        let start = field(&ready["snapshot"], "before");
        let left = if request["operation"] == "accountEnable" {
            object["flags"].as_u64().map(|n| (n & !2).to_string())
        } else {
            edits::left(request)
        };
        let endless = |v: &str| matches!(v, "0" | "9223372036854775807");
        let same = left.is_none_or(|left| left == start || op == "accountExpiry" && endless(&left) && endless(start));
        if !same || person && field(&ready["snapshot"], "link") != before {
            return Err(CHANGED.into());
        }
        Ok(())
    }

    /// Bandeau posé au-dessus de l’aperçu ordinaire.
    pub(super) fn undo_panel(&self, out: &mut String) {
        let Some(undoing) = &self.undoing else { return };
        let _ = write!(
            out,
            r#"<section class="card tint ad-undo"><strong>Action inverse du reçu du {}</strong><p>Objet et valeur relus : rien n’a changé depuis l’écriture. Rien n’est envoyé avant votre confirmation.</p>"#,
            crate::formats::at_plain(&undoing.receipt)
        );
        if undoing.operation == "accountEnable" {
            let name = self.detail.as_ref().map(|d| field(d, "name")).unwrap_or_default();
            let _ = write!(
                out,
                r#"<div class="actions"><button class="danger" data-op="accountEnable">Réactiver {}…</button></div>"#,
                e(name)
            );
        }
        if let Some(link) = &self.membership {
            Self::link_ready(out, link);
        }
        out.push_str("</section>");
    }
    /// Vrai quand la fiche ouverte porte une action inverse à confirmer.
    pub(super) fn undoes(&self) -> bool {
        self.undoing.is_some()
    }
    /// Dans la liste des reçus : le bouton, ou la raison de son absence.
    pub(super) fn undo_choice(&self, out: &mut String, i: usize, record: &Value) {
        if let Some(op) = record["undo"]["operation"].as_str() {
            // La classe suit l’interrupteur de l’action proposée.
            let class = if op == "accountEnable" { "ad-can-enable".into() } else { format!("ad-{op}") };
            let _ = write!(
                out,
                r#"<button class="outline {class}" data-op="undoRecord" data-key="{i}">Préparer l’action inverse</button>"#
            );
        } else if let Some(why) = record["undo"]["why"].as_str() {
            let _ = write!(out, r#"<small class="ad-undo-why">Pas d’action inverse. {}</small>"#, e(why));
        }
    }
}
