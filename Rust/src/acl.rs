//! Audit local en lecture seule. La décision d'accès reste celle de WAPT.
//!
//! WAPT 2.6 expose get_acls sur waptserver_login et documente user_acls.
//! https://www.wapt.fr/apidoc/wapt-2.6/windows/index_setuphelpers.html
//! https://www.wapt.fr/fr/doc-2.6/wapt-security-configuration-server.html
//! La forme historique périmètre -> liste de droits vient de get_user_acls
//! https://github.com/tranquilit/WAPT/blob/branch-1.8.2/waptserver/auth.py
//! WAPT Enterprise 2.6.1 (auth.py, get_user_acls et has_any_right)
//! expose directement un dictionnaire droit -> booléen ou périmètres.
//! Aucun format Enterprise inconnu n'est interprété comme une autorisation.
//! https://www.wapt.fr/fr/doc-2.6/wapt-security-configuration-console.html
//! https://www.wapt.fr/fr/doc-2.6/wapt-server-advanced-configuration.html

use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Default)]
struct Review {
    rows: Vec<Value>,
    tips: Vec<&'static str>,
}

impl Review {
    fn add(&mut self, scope: &str, name: &str, status: &str, level: &str, advice: &str) {
        self.rows.push(json!({
            "scope": scope, "name": name, "status": status, "level": level, "advice": advice
        }));
    }

    fn tip(&mut self, advice: &'static str) {
        if !self.tips.contains(&advice) {
            self.tips.push(advice);
        }
    }

    fn finish(mut self, source: &str, profile: &str, summary: &str, warning: &str) -> Value {
        self.rows.sort_by_key(|row| match row["level"].as_str() {
            Some("high") => 0,
            Some("review") => 1,
            _ => 2,
        });
        json!({
            "source": source, "profile": profile, "summary": summary,
            "warning": warning, "rows": self.rows, "recommendations": self.tips
        })
    }
}

// Les libellés inconnus ne traversent jamais la frontière vers la WebView.
// Les codes historiques et les libellés de la rubrique « List of rights »
// (WAPT 2.6 et 2.7) servent uniquement à nommer des observations. Un libellé
// peut avoir des espaces ou des traits de soulignement. Aucun code n'est envoyé.
fn right(code: &str) -> Option<&'static str> {
    Some(match code {
        "admin" => "Administration",
        "view" => "Consultation du parc",
        "view_with_certificate" => "Consultation avec certificat",
        "register_host" | "register_hosts" => "Enregistrement de postes",
        "edit_hosts" | "edit_host_package" => "Modification des paquets machine",
        "assign_package" => "Affectation de paquets",
        "edit_base_package" | "edit_packages" => "Modification des paquets de base",
        "edit_group_package" | "edit_groups" => "Modification des groupes de paquets",
        "edit_unit_package" | "edit_org_units" => "Modification des paquets d’unité d’organisation",
        "edit_wua_package" | "edit_wua" | "edit_wsus_package" => {
            "Modification des règles de mise à jour Windows"
        }
        "edit_profile_package" | "edit_ad_groups" => "Modification des profils",
        "edit_self_service_package" | "edit_self-service" | "edit_selfservice_package" => {
            "Modification du libre-service"
        }
        "edit_config_packages" => "Modification des paquets de configuration",
        "trigger_host_upgrade" | "apply_upgrades" | "apply_upgrade" => "Lancement de mises à jour",
        "trigger_host_action" | "remote_hosts_actions" => "Actions distantes sur les postes",
        "unregister_host" | "unregister_hosts" => "Désinscription de postes",
        "edit_report" | "edit_reports" => "Modification des rapports",
        "run_report" | "run_reports" => "Exécution des rapports",
        "view_audit_data" => "Lecture des données d’audit",
        "update_audit_data" => "Modification des données d’audit",
        "wads_admin" => "Administration WADS",
        "wads_host_deploy" => "Déploiement de machines WADS",
        "wads_view" => "Consultation WADS",
        "edit_repo" | "edit_repo_rules" => "Modification des dépôts secondaires",
        "accounts_manage" | "manage_accounts" => "Gestion de comptes",
        "edit_audit_package" => "Modification des paquets d’audit",
        "add_asset" => "Ajout de ressources",
        _ => return None,
    })
}

fn assessment(code: &str, profile: &str, wildcard: bool) -> (&'static str, &'static str) {
    match code {
        "admin" => ("high", "Réserver ce droit à un compte d’administration nominatif. Vérifier le périmètre et le second facteur."),
        "view" if wildcard => ("review", "Confirmer le besoin de visibilité globale. Une vue limitée aux certificats peut suffire."),
        "view" | "view_with_certificate" => ("info", "Vérifier la correspondance entre le certificat et le parc confié au technicien."),
        "run_report" | "run_reports" if profile == "reports" => ("info", "Contrôler le contenu des rapports que ce compte peut consulter."),
        "run_report" | "run_reports" => ("review", "Confirmer le besoin de consulter les résultats des rapports."),
        "edit_report" | "edit_reports" => ("high", "Séparer la création des requêtes de leur exécution. Pour lire des rapports existants, vérifier le seul droit d’exécution."),
        "unregister_host" | "unregister_hosts" => ("high", "Vérifier la justification des retraits de machines et limiter ce droit au parc concerné."),
        "accounts_manage" | "manage_accounts" => ("high","Contrôler la délégation et les comptes placés sous la responsabilité de ce gestionnaire."),
        "wads_admin" => ("high","Distinguer la gestion des images et le droit de déploiement sur les postes."),
        "wads_host_deploy" => ("high","Confirmer les postes autorisés pour le déploiement de systèmes et la procédure de validation."),
        "wads_view" | "view_audit_data" => ("review","Vérifier si la consultation de ces données fait partie des missions du compte."),
        "trigger_host_upgrade" | "apply_upgrade" | "apply_upgrades" if profile == "deployment" && !wildcard =>
            ("info", "Confirmer les fenêtres de maintenance et le périmètre des postes concernés."),
        _ if profile == "view" || profile == "reports" =>
            ("high", "Cette capacité dépasse une mission de lecture. Examiner son attribution directe et les rôles associés."),
        _ if wildcard => ("high", "Vérifier si une délégation limitée aux certificats ou aux paquets concernés suffit."),
        "trigger_host_action" | "remote_hosts_actions" => ("review", "Distinguer les interventions à distance du déclenchement des mises à jour."),
        _ => ("review", "Contrôler les paquets et le périmètre autorisés pour cette mission."),
    }
}

fn scope_label(id: &str) -> Option<String> {
    if id == "*" {
        return Some("Tous les périmètres (*)".into());
    }
    // Ne jamais restituer une clé brute qui pourrait contenir un secret.
    if matches!(id.len(), 40 | 64) && id.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Some(format!("Certificat {}…{}", &id[..10], &id[id.len() - 6..]));
    }
    None
}

fn unavailable(profile: &str, warning: &str) -> Value {
    let mut review = Review::default();
    review.tip("Vérifier que l’agent transmet les ACL à la connexion, puis rouvrir la session après toute modification des droits.");
    review.finish("Session WAPT", profile, "Droits non déterminés", warning)
}

/// Le fragment fourni par l’hôte est {"user_acls": ...}. On accepte aussi
/// l’enveloppe de connexion publiée, sans parcourir ni recopier les autres champs.
pub fn audit(login: &Value, profile: &str) -> Value {
    let profile = match profile {
        "view" | "reports" | "deployment" => profile,
        _ => "audit",
    };
    if login.get("success").is_some_and(|v| v != true)
        || login
            .get("error")
            .is_some_and(|v| !v.is_null() && v != false && v != "")
    {
        return unavailable(profile, "La connexion n’a pas été confirmée.");
    }
    let mut candidates = [
        login.get("user_acls"),
        login.pointer("/result/user_acls"),
        login.pointer("/auth_result/user_acls"),
        login.pointer("/result/auth_result/user_acls"),
    ]
    .into_iter()
    .flatten();
    let Some(acl) = candidates.next() else {
        return unavailable(
            profile,
            "Le serveur n’a pas fourni les droits de la session.",
        );
    };
    if candidates.any(|v| v != acl) {
        return unavailable(
            profile,
            "Les listes de droits reçues se contredisent. Vérifier la session et ses périmètres.",
        );
    }
    let Some(scopes) = acl.as_object() else {
        return unavailable(
            profile,
            "Les ACL sont absentes ou leur format n’est pas reconnu.",
        );
    };
    if scopes.is_empty() {
        return unavailable(
            profile,
            "La liste reçue est vide. Elle ne permet pas de conclure à une absence de droits.",
        );
    }

    let mut review = Review::default();
    let (mut entries, mut groups, mut hidden) = (0usize, 0usize, 0usize);
    for (i, (id, permissions)) in scopes.iter().enumerate() {
        if let Some(title) = right(id) {
            let (scope, active, status) = match permissions {
                Value::Bool(true) => ("Sans restriction déclarée".to_owned(), true, "Autorisé"),
                Value::Bool(false) => ("Aucun".to_owned(), false, "Non accordé"),
                Value::Array(values)
                    if values
                        .iter()
                        .all(|v| v.as_str().is_some_and(|s| !s.trim().is_empty())) =>
                {
                    if values.is_empty() {
                        ("Liste vide".to_owned(), false, "Non accordé")
                    } else {
                        (
                            format!("Périmètres déclarés · {}", values.len()),
                            true,
                            "Restreint",
                        )
                    }
                }
                _ => {
                    hidden += 1;
                    continue;
                }
            };
            let (level, advice) = if active {
                assessment(id, profile, permissions == true)
            } else {
                ("info","Ce droit n’est pas accordé dans cette entrée. Vérifier également l’administration générale.")
            };
            if active && id == "admin" {
                review.tip("Revoir les bénéficiaires de l’administration et le second facteur.");
            }
            if active {
                groups += 1
            }
            entries += 1;
            review.add(&scope, &format!("{title} · {id}"), status, level, advice);
            continue;
        }
        let (Some(label), Some(list)) = (scope_label(id), permissions.as_array()) else {
            hidden += 1;
            continue;
        };
        let label = if id == "*" {
            label
        } else {
            format!("{label} · n° {}", i + 1)
        };
        let mut codes = BTreeMap::new();
        let mut unknown = 0usize;
        for value in list {
            if let Some(raw) = value.as_str().filter(|s| s.len() <= 64) {
                let code = raw.to_ascii_lowercase().replace(' ', "_");
                if let Some(title) = right(&code) {
                    codes.insert(code, (title, raw));
                    continue;
                }
            }
            unknown += 1;
        }
        if !codes.is_empty() {
            groups += 1;
        }
        if codes.contains_key("admin") {
            review.tip("Isoler les tâches administratives des usages quotidiens et confirmer les bénéficiaires de la délégation.");
        }
        if (codes.contains_key("edit_report") || codes.contains_key("edit_reports"))
            && (codes.contains_key("run_report") || codes.contains_key("run_reports"))
        {
            review.tip("Vérifier si un seul compte doit à la fois concevoir et lancer les rapports sur ce périmètre.");
        }
        if unknown > 0 || list.is_empty() {
            hidden += 1;
            let status = if list.is_empty() {
                "Liste vide".to_owned()
            } else {
                format!("Entrées non interprétées · {unknown}")
            };
            review.add(
                &label,
                "Portée à confirmer",
                &status,
                "review",
                "Vérifier les restrictions et les refus sur le serveur avant toute action.",
            );
        }
        for (code, (name, raw)) in codes {
            let (level, advice) = assessment(&code, profile, id == "*");
            let title = format!("{name} · {raw}");
            review.add(&label, &title, "Mentionné dans les ACL", level, advice);
            entries += 1;
        }
    }
    if entries == 0 {
        return unavailable(
            profile,
            "Aucun droit reconnu dans la réponse. Les entrées inconnues ont été masquées.",
        );
    }
    match profile {
        "view" => review.tip("Pour la consultation, vérifier si une vue limitée aux postes de l’équipe suffit."),
        "reports" => review.tip("Pour les rapports existants, examiner le droit « Lancer requête » et les données accessibles au compte."),
        "deployment" => review.tip("Distinguer l’affectation des paquets, le déclenchement des mises à jour et l’administration des postes."),
        _ => review.tip("Comparer les droits aux missions actuelles et vérifier les accès hérités des rôles et des groupes AD."),
    }
    let summary = if scopes.keys().any(|id| right(id).is_some()) {
        format!("Droits examinés · {entries}   |   Autorisés ou restreints · {groups}")
    } else {
        format!("Droits identifiés par périmètre · {entries}   |   Périmètres reconnus · {groups}")
    };
    let mut warning = String::new();
    if hidden > 0 {
        warning.push_str(
            "Lecture partielle. Des entrées vides ou de format inconnu ont été ignorées. ",
        );
    }
    warning.push_str("Droits déclarés par WAPT, avec leur date. WAPT décide de chaque accès selon les restrictions et les certificats applicables.");
    review.finish("Session WAPT", profile, &summary, &warning)
}

const AUDITED: &[&str] = &[
    "default_ldap_users_acls",
    "ldap_auth_server",
    "ldap_auth_base_dn",
    "wapt_admin_group",
    "wapt_admin_group_dn",
    "ldap_nesting_group_support",
    "ldap_primary_group_ad_support",
    "htpasswd_path",
    "require_totp_for_admin",
    "trusted_users_certificates_folder",
    "trusted_signers_certificates_folder",
];

// Les valeurs des paramètres étrangers à cette revue ne sont jamais conservées.
fn options(text: &str) -> Result<BTreeMap<String, &str>, String> {
    let mut found = false;
    let mut in_options = false;
    let mut fields = BTreeMap::new();
    if text.contains('\0') {
        return Err("Configuration illisible. Utilisez un fichier INI en UTF-8.".into());
    }
    for raw in text.trim_start_matches('\u{feff}').lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(['#', ';']) {
            continue;
        }
        if line.starts_with('[') {
            if !line.ends_with(']') {
                return Err("En-tête de section INI incomplet.".into());
            }
            in_options = line.eq_ignore_ascii_case("[options]");
            if in_options && found {
                return Err("La section [options] apparaît plusieurs fois.".into());
            }
            found |= in_options;
            continue;
        }
        if !in_options {
            continue;
        }
        let Some((key, value)) = line.split_once(['=', ':']) else {
            return Err("La section [options] contient une ligne ambiguë.".into());
        };
        let key = key.trim().to_ascii_lowercase();
        if AUDITED.contains(&key.as_str()) && fields.insert(key, value.trim()).is_some() {
            return Err("Un paramètre de contrôle d’accès apparaît plusieurs fois.".into());
        }
    }
    if !found || fields.is_empty() {
        return Err("Aucun paramètre de contrôle d’accès reconnu dans [options].".into());
    }
    Ok(fields)
}

fn flag(value: &str) -> Option<bool> {
    if ["true", "1", "on", "yes"]
        .iter()
        .any(|x| value.eq_ignore_ascii_case(x))
    {
        Some(true)
    } else if ["false", "0", "off", "no"]
        .iter()
        .any(|x| value.eq_ignore_ascii_case(x))
    {
        Some(false)
    } else {
        None
    }
}

/// Cinq gestes de la console et les droits qui les permettent. Un seul suffit.
const GESTURES: [(&str, &str, &[&str]); 5] = [
    ("view", "Consulter le parc", &["view"]),
    ("act", "Agir sur un poste ou installer un paquet", &["trigger_host_action"]),
    ("upgrade", "Lancer les mises à jour en attente", &["trigger_host_upgrade", "trigger_host_action"]),
    ("accounts", "Gérer les droits des comptes", &["manage_accounts"]),
    ("images", "Préparer un déploiement d’image", &["wads_host_deploy", "wads_admin"]),
];
/// Droits de WAPT 2.6.1 et 2.7 cités par le répertoire des opérations de la page.
const DECLARED: &[&str] = &[
    "admin", "view", "register_host", "unregister_host", "trigger_host_action", "trigger_host_upgrade",
    "assign_package", "edit_host_package", "edit_base_package", "edit_group_package", "edit_unit_package",
    "edit_profile_package", "edit_wsus_package", "edit_selfservice_package", "edit_audit_package",
    "edit_repo_rules", "run_report", "edit_report", "update_audit_data", "wads_view", "wads_host_deploy",
    "wads_admin", "add_asset", "manage_accounts",
];
/// Nom français d’un droit connu. Un code inconnu n’est jamais répété.
pub(crate) fn title(code: &str) -> Option<&'static str> {
    right(code)
}
/// Une réponse donne-t-elle au moins un droit lisible ?
pub(crate) fn readable(acls: &Value) -> bool {
    !audit(&json!({"user_acls":acls}), "audit")["rows"].as_array().is_none_or(Vec::is_empty)
}
/// Ce que le compte peut faire d’après les droits déclarés à la connexion. WAPT garde la
/// décision à chaque demande. Une réponse illisible ou contradictoire reste inconnue.
pub fn able(login: &Value, at: &str) -> Value {
    let known = !audit(login, "audit")["rows"].as_array().is_none_or(Vec::is_empty);
    let found = ["/user_acls", "/result/user_acls", "/auth_result/user_acls", "/result/auth_result/user_acls"]
        .iter()
        .find_map(|p| login.pointer(p))
        .and_then(Value::as_object)
        .filter(|_| known);
    // 2 : partout, 1 : sur une partie du parc, 0 : non accordé.
    let level = |code: &str| {
        let Some(map) = found else { return 0 };
        let direct = match map.get(code) {
            Some(Value::Bool(true)) => 2,
            Some(Value::Array(l)) if l.iter().any(|v| v.as_str().is_some_and(|s| !s.trim().is_empty())) => 1,
            _ => 0,
        };
        // Forme historique : périmètre, puis liste de droits.
        let listed = map.iter().filter(|(id, _)| right(id).is_none() && scope_label(id).is_some());
        listed
            .filter(|(_, v)| {
                v.as_array().is_some_and(|l| {
                    let same = |s: &str| s.to_ascii_lowercase().replace(' ', "_") == code;
                    l.iter().any(|v| v.as_str().is_some_and(same))
                })
            })
            .map(|(id, _)| if id == "*" { 2 } else { 1 })
            .fold(direct, i32::max)
    };
    let word = |best: i32| match best {
        _ if found.is_none() => "unknown",
        2 => "yes",
        1 => "scope",
        _ => "no",
    };
    let rows = GESTURES.map(|(key, title, rights)| {
        let best = rights.iter().copied().chain(["admin"]).map(level).max().unwrap_or(0);
        json!({"key":key,"title":title,"state":word(best),"needs":rights})
    });
    // Chaque droit tel que déclaré : l’administration, qui les vaut tous, reste une ligne à part.
    let rights = DECLARED.iter().map(|code| json!({"code":code,"title":right(code),"state":word(level(code))}));
    json!({"at":at,"rows":rows,"rights":rights.collect::<Vec<_>>()})
}

/// Lecture de waptserver.ini côté natif. Aucun chemin, groupe, identifiant,
/// mot de passe, contenu de certificat ou texte de configuration n’est renvoyé.
pub fn review_ini(text: &str) -> Result<Value, String> {
    let fields = options(text)?;
    let configured = |key: &str| {
        fields
            .get(key)
            .is_some_and(|s| !s.is_empty() && !s.eq_ignore_ascii_case("none"))
    };
    let mut review = Review::default();
    let ldap = configured("ldap_auth_server");
    let base = configured("ldap_auth_base_dn");
    let scope = "Annuaire AD";
    if ldap || base {
        let paired = ldap && base;
        review.add(
            scope,
            "Serveur et base LDAP",
            if paired {
                "Renseignés"
            } else {
                "Configuration partielle"
            },
            if paired { "info" } else { "review" },
            "Vérifier les comptes couverts par la base de recherche et les groupes autorisés.",
        );
    }
    if ldap || base || fields.contains_key("default_ldap_users_acls") {
        let (status, level, advice) = match fields.get("default_ldap_users_acls").copied() {
            Some("admin") => ("Administration","high","Examiner les privilèges des nouveaux comptes. Préférer un accès minimal puis des délégations nominatives."),
            Some("view") => ("Consultation","info","Vérifier que les nouveaux comptes peuvent consulter le parc prévu."),
            None => ("Non précisé · défaut documenté view","review","Vérifier la valeur réellement utilisée sur le serveur."),
            _ => ("Valeur à confirmer","review","Contrôler les droits par défaut dans la configuration active de cette version."),
        };
        review.add(scope, "Droits LDAP initiaux", status, level, advice);
    }
    if configured("wapt_admin_group") {
        let count = fields["wapt_admin_group"]
            .split(',')
            .filter(|v| !v.trim().is_empty())
            .count();
        review.add(
            scope,
            "Groupes autorisés à se connecter",
            &format!("Entrées · {count}"),
            if count == 1 { "info" } else { "review" },
            "Vérifier la composition des groupes et les droits des comptes qui en sont membres.",
        );
    } else if ldap {
        review.add(
            scope,
            "Groupes autorisés à se connecter",
            "wapt_admin_group non renseigné",
            "review",
            "Confirmer la restriction d’accès au serveur pour les utilisateurs de l’annuaire.",
        );
    }
    if configured("wapt_admin_group_dn") {
        review.add(
            scope,
            "Ancien paramètre wapt_admin_group_dn",
            "Présent",
            "review",
            "Vérifier la version du serveur et la prise en compte du paramètre wapt_admin_group.",
        );
    }
    for (key, label) in [
        ("ldap_nesting_group_support", "Groupes imbriqués"),
        ("ldap_primary_group_ad_support", "Groupe principal AD"),
    ] {
        if let Some(value) = fields.get(key) {
            let (status, level) = match flag(value) {
                Some(true) => ("Activé", "review"),
                Some(false) => ("Désactivé", "info"),
                None => ("Valeur indéterminée", "review"),
            };
            review.add(
                scope,
                label,
                status,
                level,
                "Contrôler les appartenances indirectes lors de la revue des accès.",
            );
        }
    }
    if let Some(value) = fields.get("require_totp_for_admin") {
        let (status, level) = match flag(value) {
            Some(true) => ("Exigé", "info"),
            Some(false) => ("Non exigé par cette option", "high"),
            None => ("Valeur indéterminée", "review"),
        };
        review.add(
            "Connexion",
            "Code temporaire des administrateurs",
            status,
            level,
            "Confirmer la protection multifacteur des comptes privilégiés sur le serveur actif.",
        );
    }
    for (key, name, advice) in [
        (
            "htpasswd_path",
            "Comptes locaux",
            "Revoir les comptes locaux encore nécessaires et les dates de départ.",
        ),
        (
            "trusted_users_certificates_folder",
            "Certificats des utilisateurs",
            "Vérifier les autorités reconnues pour les utilisateurs.",
        ),
        (
            "trusted_signers_certificates_folder",
            "Certificats des signataires",
            "Vérifier les autorités reconnues pour les signataires de paquets.",
        ),
    ] {
        if fields.contains_key(key) {
            review.add(
                "Serveur",
                name,
                if configured(key) {
                    "Chemin renseigné"
                } else {
                    "Chemin non renseigné"
                },
                "review",
                advice,
            );
        }
    }
    let high = review
        .rows
        .iter()
        .filter(|row| row["level"] == "high")
        .count();
    let summary = format!(
        "Points examinés · {}   |   Prioritaires · {high}",
        review.rows.len()
    );
    review.tip("Comparer ces paramètres aux ACL de la session et aux droits attribués aux comptes nominatifs.");
    Ok(review.finish("waptserver.ini","audit",&summary,
                     "Revue locale du fichier fourni. Les paramètres actifs, les rôles et les appartenances aux groupes restent à confirmer."))
}

#[cfg(test)]
mod tests {
    use super::*;
    const SECRET: &str = "SECRET-NE-PAS-TRANSMETTRE";

    #[test]
    fn wapt_261_boolean_or_restricted() {
        let data = audit(
            &json!({"user_acls":{"admin":false,"view":true,
          "edit_wsus_package":[SECRET],"edit_repo_rules":[],"edit_selfservice_package":[null]}}),
            "view",
        );
        let rows = data["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 4);
        assert_eq!(
            rows.iter().filter(|r| r["status"] == "Non accordé").count(),
            2
        );
        assert_eq!(rows[0]["status"], "Restreint");
        assert!(!data.to_string().contains(SECRET));
        assert!(data["warning"].as_str().unwrap().contains("partielle"));
    }

    #[test]
    fn permission_scope_and_profile() {
        let cert = "9ABC".repeat(16);
        let login = json!({"success":true,"result":{
            "token":SECRET,"user_acls":{"*":["view","admin","admin"], (cert.clone()):["trigger_host_upgrade","run_report"]}
        }});
        let data = audit(&login, "deployment");
        let rows = data["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 4);
        assert!(rows[0]["name"].as_str().unwrap().contains("admin"));
        assert_eq!(rows[0]["level"], "high");
        assert!(rows[0]["scope"].as_str().unwrap().contains('*'));
        assert!(rows.iter().any(
            |r| r["level"] == "info" && r["scope"].as_str().unwrap().starts_with("Certificat")
        ));
        let view = audit(&login, "view");
        assert!(view["rows"].as_array().unwrap().iter().any(|r| r["name"]
            .as_str()
            .unwrap()
            .contains("trigger_host_upgrade")
            && r["level"] == "high"));
        assert!(!data.to_string().contains(SECRET));
        assert!(!data.to_string().contains(&cert));
    }

    #[test]
    fn no_inference_on_absent_unknown_or_inconsistent_metadata() {
        for input in [
            json!({}),
            json!({"user_acls":null}),
            json!({"user_acls":{}}),
            json!({"token":SECRET,"user_acls":{"*":[{"admin":false},SECRET]}}),
            json!({"user_acls":{"*":{"admin":false}}}),
            json!({"user_acls":{"*":["admin"]},"auth_result":{"user_acls":{"*":[]}}}),
            json!({"success":false,"result":{"user_acls":{"*":["admin"]}}}),
            json!({"user_acls":{(SECRET):["admin"]}}),
        ] {
            let result = audit(&input, SECRET);
            assert_eq!(result["rows"], json!([]));
            assert!(!result["warning"].as_str().unwrap().is_empty());
            assert!(!result.to_string().contains(SECRET));
        }
    }

    #[test]
    fn partial_permissions_and_review_of_report_access() {
        let result = audit(
            &json!({"user_acls":{"*":["Edit Reports","Run Reports","WADS view",SECRET]}}),
            "reports",
        );
        assert_eq!(result["rows"].as_array().unwrap().len(), 4);
        assert_eq!(result["rows"][0]["level"], "high");
        assert!(result["warning"].as_str().unwrap().contains("partielle"));
        assert!(!result.to_string().contains(SECRET));
        assert_eq!(result["recommendations"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn review_ignores_all_credentials_groups_and_paths() {
        let cfg = format!("\u{feff}[options]\r\nwapt_password={SECRET}\r\nldap_account_service_password={SECRET}\r\nldap_auth_server={SECRET}\r\nldap_auth_base_dn=DC={SECRET}\r\nwapt_admin_group={SECRET},{SECRET}\r\nhtpasswd_path=C:\\{SECRET}\\test\r\nrequire_totp_for_admin=false\r\ndefault_ldap_users_acls=admin\r\n[elsewhere]\r\ndefault_ldap_users_acls=view");
        let result = review_ini(&cfg).unwrap();
        assert!(!result.to_string().contains(SECRET));
        assert_eq!(
            result["rows"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|v| v["level"] == "high")
                .count(),
            2
        );
    }

    #[test]
    fn review_default_ini_and_no_leak_on_invalid_file() {
        let result =
            review_ini("[options]\n# default_ldap_users_acls=admin\ndefault_ldap_users_acls=view")
                .unwrap();
        assert_eq!(result["rows"][0]["status"], "Consultation");
        for bad in [
            "[options]\ndefault_ldap_users_acls=view\ndefault_ldap_users_acls=admin",
            "[options]\n[options]",
            "[wrong]\nldap_auth_server=x",
            "[options]\nwapt_password=secret",
            "[options]\0",
        ] {
            let err = review_ini(&format!("{bad}\nwapt_password={SECRET}")).unwrap_err();
            assert!(!err.contains(SECRET));
        }
    }

    #[test]
    fn able_reads_both_forms_and_never_guesses() {
        let states = |v: Value| {
            let rows = able(&v, "2026-12-30T18:24:00Z")["rows"].clone();
            rows.as_array().unwrap().iter().map(|r| r["state"].as_str().unwrap().to_owned()).collect::<Vec<_>>()
        };
        assert_eq!(states(json!({"user_acls":{"admin":true}})), ["yes"; 5]);
        assert_eq!(
            states(json!({"user_acls":{"admin":false,"view":true,"trigger_host_action":[SECRET],"wads_view":true}})),
            ["yes", "scope", "scope", "no", "no"]
        );
        assert_eq!(states(json!({"user_acls":{"*":["view"],"0123456789012345678901234567890123456789":["trigger_host_upgrade"]}})),
            ["yes", "no", "scope", "no", "no"]);
        assert_eq!(states(json!({"user_acls":{"view":true,"trigger_host_action":[]}})), ["yes", "no", "no", "no", "no"]);
        // Rien de reçu, liste vide ou réponses contradictoires : aucun refus n’est inventé.
        for v in [json!(null), json!({"user_acls":{}}), json!({"user_acls":null}),
            json!({"user_acls":{"admin":true},"result":{"user_acls":{"view":true}}})] {
            assert_eq!(states(v), ["unknown"; 5]);
        }
        assert!(!able(&json!({"user_acls":{"view":[SECRET]}}), "").to_string().contains(SECRET));
        // Droit par droit, sans l’étendre par l’administration. Chaque code a son nom.
        let of = |v: Value, code: &str| {
            let all = able(&v, "")["rights"].as_array().unwrap().clone();
            assert!(all.len() == DECLARED.len() && all.iter().all(|r| r["title"].is_string()));
            all.iter().find(|r| r["code"] == code).unwrap()["state"].clone()
        };
        let some = json!({"user_acls":{"admin":true,"view":[SECRET],"run_report":false}});
        assert_eq!(["admin", "view", "run_report", "add_asset"].map(|c| of(some.clone(), c)), ["yes", "scope", "no", "no"]);
        assert_eq!(of(json!({"user_acls":{}}), "view"), "unknown");
        // La délégation de comptes de la 2.7 se lit, même seule.
        assert_eq!(states(json!({"user_acls":{"manage_accounts":true}})), ["no", "no", "no", "yes", "no"]);
        assert!(readable(&json!({"view":true})) && !readable(&json!({})) && !readable(&json!({"zzz":true})) && !readable(&json!([])));
    }
}
