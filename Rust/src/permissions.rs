//! Contrat public WAPT Enterprise 2.6.1.17765, server.py users_acls,
//! auth.py ALL_ACLS et contrôles WADS / audit. Adaptation indépendante.
//! Le transport vérifie la session, l'édition et la version avant écriture.
//! Ni création ni suppression. Une seule entrée modifiée par confirmation.
use serde_json::{json, Value};
use std::collections::{hash_map::RandomState, HashSet};
use std::hash::BuildHasher;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const ENDPOINT: &str = "/api/v3/users_acls";
const CONFIG: &str = "/api/v3/global_config";
/// Durée de validité d’un aperçu, affichée dans sa confirmation.
const CONFIRM: Duration = Duration::from_secs(180);
const RELOAD: &str =
    "Les droits ou l’identité ont changé. Rechargez les comptes et vérifiez les modifications.";
const UNKNOWN: &str = "Enregistrement non confirmé. Rechargez les droits et contrôlez WAPT avant toute nouvelle demande.";
const RIGHTS: &[(&str, &str)] = &[
    ("view", "Consulter le parc"),
    ("register_host", "Inscrire des postes"),
    ("unregister_host", "Désinscrire des postes"),
    ("trigger_host_action", "Lancer des actions distantes"),
    ("trigger_host_upgrade", "Lancer les mises à jour"),
    ("assign_package", "Affecter des paquets"),
    ("edit_host_package", "Modifier les paquets machine"),
    ("edit_base_package", "Modifier les paquets de base"),
    ("edit_group_package", "Modifier les groupes de paquets"),
    ("edit_unit_package", "Modifier les unités d’organisation"),
    ("edit_profile_package", "Modifier les profils AD"),
    ("edit_wsus_package", "Modifier les règles Windows Update"),
    ("edit_selfservice_package", "Modifier le libre-service"),
    ("edit_repo_rules", "Modifier les règles des dépôts"),
    ("run_report", "Exécuter des rapports"),
    ("edit_report", "Modifier les rapports"),
    ("update_audit_data", "Modifier les données d’audit"),
    ("wads_view", "Consulter WADS"),
    ("wads_host_deploy", "Déployer avec WADS"),
    ("wads_admin", "Administrer WADS"),
    ("admin", "Administrer WAPT"),
];
const CERT_FIELDS: [&str; 3] = [
    "_waptusers_user_certificate",
    "_waptusers_user_fingerprint",
    "_waptusers_user_fingerprint_sha1",
];

#[derive(Default)]
pub struct Permissions {
    accounts: Vec<Value>,
    owner: String,
    pending: Option<Preview>,
}

struct Preview {
    id: u64,
    token: String,
    next: Value,
    created: Instant,
}

fn account_name(row: &Value) -> &str {
    row["username"].as_str().unwrap_or("")
}
fn local_part(name: &str) -> String {
    name.rsplit('\\')
        .next()
        .unwrap_or("")
        .split('@')
        .next()
        .unwrap_or("")
        .trim()
        .to_lowercase()
}
fn positive(v: &Value) -> Option<u64> {
    v.as_u64()
        .filter(|n| (1..=9_007_199_254_740_991).contains(n))
}
fn check_accounts(data: Value) -> Result<Vec<Value>, String> {
    let Value::Array(rows) = data else {
        return Err("Liste des ACL WAPT illisible.".into());
    };
    let mut ids = HashSet::new();
    let mut names = HashSet::new();
    let mut uids = HashSet::new();
    for row in &rows {
        let name = account_name(row);
        if !positive(&row["id"]).is_some_and(|id| ids.insert(id))
            || name.is_empty()
            || name.len() > 512
            || name.trim() != name
            || name.chars().any(|c| {
                c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
            || !names.insert(name.to_lowercase())
            || positive(&row["_waptusers_id"]).is_some_and(|id| !uids.insert(id))
        {
            return Err("Identité de compte absente ou ambiguë dans les ACL WAPT.".into());
        }
    }
    Ok(rows)
}

fn protection(row: &Value, owner: &str, roles: bool) -> &'static str {
    let name = account_name(row);
    if roles {
        return "Cette version utilise des rôles. La modification est réservée au format WAPT 2.6.1.";
    }
    if name.contains(['*', '?']) || local_part(name).is_empty() {
        return "Règle globale ou générique protégée.";
    }
    if local_part(name) == local_part(owner) {
        return "Le compte de la session est protégé.";
    }
    if row["_waptusers_user_fingerprint"] == "admin" {
        return "Le compte principal WAPT est protégé.";
    }
    if [
        "signature",
        "signed_attributes",
        "signer",
        "signer_certificate",
        "signer_fingerprint",
        "signature_date",
    ]
    .iter()
    .any(|&k| !row[k].is_null() && row[k] != "")
    {
        return "ACL signée ou associée à un signataire. Sa signature doit être préservée.";
    }
    if positive(&row["_waptusers_id"]).is_none()
        || row["_waptusers_name"] != name
        || !matches!(row.get("acls"), Some(Value::Object(_) | Value::Null))
        || CERT_FIELDS
            .iter()
            .chain(["created_by", "created_on"].iter())
            .any(|&field| !matches!(row.get(field), Some(Value::String(_) | Value::Null)))
    {
        return "Identité, certificat ou métadonnées incomplets.";
    }
    ""
}
fn has_roles(rows: &[Value]) -> bool {
    rows.iter().any(|r| {
        ["managed_by", "is_role", "roles", "_waptusers_roles"]
            .iter()
            .any(|&k| r.get(k).is_some())
    })
}
fn state(v: Option<&Value>) -> &'static str {
    match v {
        None | Some(Value::Null) => "unset",
        Some(Value::Bool(true)) => "allow",
        Some(Value::Bool(false)) => "deny",
        Some(Value::Array(_)) => "scope",
        _ => "opaque",
    }
}
// La projection SQLite du test de présence OTP peut être numérique.
fn otp(row: &Value) -> bool {
    row["_has_otp"] == true || row["_has_otp"] == 1
}

fn describe(rows: &[Value], owner: &str) -> Value {
    let roles = has_roles(rows);
    let list = rows
        .iter()
        .map(|r| {
            let mut rights = json!({});
            let mut scopes = json!({});
            let mut hidden = 0;
            if let Some(fields) = r["acls"].as_object() {
                for (key, value) in fields {
                    if !RIGHTS.iter().any(|&(code, _)| code == key) {
                        hidden += 1;
                        continue;
                    }
                    rights[key] = json!(state(Some(value)));
                    if let Some(items) = value.as_array() {
                        scopes[key] = json!(items.len())
                    }
                }
            }
            let expires = r["expiration_date"]
                .as_str()
                .filter(|s| {
                    s.len() <= 40
                        && s.chars()
                            .all(|c| c.is_ascii_digit() || "-+:TZ. ".contains(c))
                })
                .unwrap_or("");
            json!({"id":r["id"],"name":account_name(r),"locked":protection(r,owner,roles),
            "certificate":r["_waptusers_user_certificate"].as_str().is_some_and(|s|!s.is_empty()),
            "local":r["_is_local_user"]==true,"otp":otp(r),"expires":expires,
            "rights":rights,"scopes":scopes,"hidden":hidden})
        })
        .collect::<Vec<_>>();
    json!({"accounts":list,"rights":RIGHTS,"roles":roles})
}

// L'horodatage de connexion évolue sans changement de droits. Tous les
// autres attributs d'identité et d'ACL sont comparés avant et après le POST.
fn snapshot(mut r: Value, after: bool) -> Value {
    if let Some(map) = r.as_object_mut() {
        map.remove("_waptusers_last_login_timestamp");
        if after {
            for field in ["updated_on", "updated_by", "acls"] {
                map.remove(field);
            }
        }
    }
    r
}
fn validate_admin(rows: &[Value], target: &Value, next: &Value) -> Result<(), String> {
    if target["acls"]["admin"] == true
        && next["admin"] != true
        && !rows.iter().any(|r| {
            r["id"] != target["id"]
                && r["acls"]["admin"] == true
                && r["expiration_date"].is_null()
                && !account_name(r).contains(['*', '?'])
                && positive(&r["_waptusers_id"]).is_some()
                && r["_waptusers_name"] == account_name(r)
        })
    {
        return Err(
            "Conservez au moins un autre administrateur nominatif sans date d’expiration.".into(),
        );
    }
    Ok(())
}
fn utc_stamp() -> Result<String, String> {
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "Horloge système invalide.")?;
    let sec = time.as_secs();
    let mut day = sec / 86400;
    let mut year = 1970;
    let leap = |y: u32| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    while year < 10000 {
        let days = if leap(year) { 366 } else { 365 };
        if day < days {
            break;
        }
        day -= days;
        year += 1;
    }
    let mut month = 1;
    for days in [
        31,
        if leap(year) { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ] {
        if day < days {
            break;
        }
        day -= days;
        month += 1;
    }
    if year >= 10000 {
        return Err("Horloge système invalide.".into());
    }
    Ok(format!(
        "{year:04}-{month:02}-{:02} {:02}:{:02}:{:02}.{:06}",
        day + 1,
        sec / 3600 % 24,
        sec / 60 % 60,
        sec % 60,
        time.subsec_micros()
    ))
}

impl Permissions {
    pub(crate) fn cancel(&mut self) {
        self.pending = None;
    }
    pub fn run(
        &mut self,
        v: &Value,
        user: &str,
        mut api: impl FnMut(&str, Option<Value>) -> Result<Value, String>,
    ) -> Result<Value, String> {
        let previous = self.pending.take();
        if self.owner != user || local_part(user).is_empty() {
            *self = Self::default();
            if local_part(user).is_empty() || v["op"] != "PermissionsList" {
                return Err("Rechargez les comptes dans la session WAPT active.".into());
            }
        }
        match v["op"].as_str() {
            Some("PermissionsList") => {
                self.accounts.clear();
                self.accounts = check_accounts(api(ENDPOINT, None)?)?;
                self.owner = user.to_owned();
                Ok(describe(&self.accounts, user))
            }
            Some("PermissionsPreview") => {
                let id = positive(&v["id"]).ok_or("Compte invalide.")?;
                let row = self.accounts.iter().find(|r| r["id"] == id).ok_or(RELOAD)?;
                let why = protection(row, user, has_roles(&self.accounts));
                if !why.is_empty() {
                    return Err(why.into());
                }
                let changes = v["changes"]
                    .as_object()
                    .ok_or("Modifications illisibles.")?;
                // L'ACL d'un compte existant peut encore être NULL tant
                // qu'aucune autorisation nominative n'a été enregistrée.
                let mut next = if row["acls"].is_null() {
                    json!({})
                } else {
                    row["acls"].clone()
                };
                let mut diff = vec![];
                for (key, new) in changes {
                    let &(_, title) = RIGHTS
                        .iter()
                        .find(|&&(k, _)| k == key)
                        .ok_or("Ce droit ne peut pas être modifié.")?;
                    let old = next.get(key);
                    if !new.is_boolean() || !matches!(state(old), "allow" | "deny" | "unset") {
                        return Err(
                            "Les périmètres et les valeurs non reconnues sont protégés.".into()
                        );
                    }
                    if old != Some(new) {
                        diff.push(json!({"code":key,"title":title,"before":state(old),"after":state(Some(new))}));
                        next[key] = new.clone()
                    }
                }
                if diff.is_empty() {
                    return Err("Aucune modification de droit.".into());
                }
                validate_admin(&self.accounts, row, &next)?;
                let token = format!("{:x}", RandomState::new().hash_one(id));
                let mut response = json!({"name":account_name(row),"token":token,"diff":diff});
                let created = Instant::now();
                crate::effects::rights()
                    .join(&mut response, CONFIRM.saturating_sub(created.elapsed()));
                self.pending = Some(Preview {
                    id,
                    token,
                    next,
                    created,
                });
                Ok(response)
            }
            Some("PermissionsApply") => {
                let preview = previous.ok_or("Prévisualisez d’abord les droits.")?;
                let rows = std::mem::take(&mut self.accounts);
                let old = rows.iter().find(|r| r["id"] == preview.id).ok_or(RELOAD)?;
                if preview.created.elapsed() >= CONFIRM {
                    return Err("Confirmation expirée. Rechargez les comptes.".into());
                }
                if v["token"] != preview.token || v["answer"] != account_name(old) {
                    return Err("Confirmation incorrecte. Rechargez les comptes.".into());
                }
                if old["acls"]["admin"] != true && preview.next["admin"] == true && !otp(old) {
                    let config = api(CONFIG, None)?;
                    if config["require_totp_for_admin"] != false
                        || (!config["cspn_toe"].is_null() && config["cspn_toe"] != false)
                    {
                        return Err("L’activation du second facteur doit être vérifiée pour ce compte avant d’attribuer l’administration.".into());
                    }
                }
                let fresh = check_accounts(api(ENDPOINT, None)?)?;
                let row = fresh.iter().find(|r| r["id"] == preview.id).ok_or(RELOAD)?;
                if !protection(row, user, has_roles(&fresh)).is_empty()
                    || snapshot(row.clone(), false) != snapshot(old.clone(), false)
                {
                    return Err(RELOAD.into());
                }
                validate_admin(&fresh, row, &preview.next)?;
                // La mise à jour WAPT réécrit aussi les trois champs publics du
                // certificat. Les recopier depuis la lecture fraîche côté Rust.
                let mut patch = json!({"_update_status":1,"id":preview.id,"username":account_name(row),
                    "acls":preview.next,"created_by":row["created_by"],"created_on":row["created_on"],
                    "updated_on":utc_stamp()?,"updated_by":user});
                for key in CERT_FIELDS {
                    patch[key] = row[key].clone()
                }
                crate::effects::sending();
                let ack = api(ENDPOINT, Some(json!([patch])));
                let verified = api(ENDPOINT, None)
                    .and_then(check_accounts)
                    .map_err(|_| UNKNOWN)?;
                let target = verified
                    .iter()
                    .find(|r| r["id"] == preview.id)
                    .ok_or(UNKNOWN)?;
                if !ack
                    .as_ref()
                    .is_ok_and(|r| r.get(preview.id.to_string()) == Some(&json!(1)))
                    || target["acls"] != preview.next
                    || snapshot(target.clone(), true) != snapshot(row.clone(), true)
                    || has_roles(&verified)
                {
                    return Err(UNKNOWN.into());
                }
                self.accounts = verified;
                let mut result = describe(&self.accounts, user);
                result["message"] = json!(format!(
                    "Droits de {} enregistrés puis vérifiés sur le serveur.",
                    account_name(row)
                ));
                Ok(result)
            }
            _ => Err("Commande de droits inconnue.".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const OWNER: &str = "moi@example.org";
    const PRIVATE: &str = "NE-PAS-TRANSMETTRE";
    fn row(id: u64, name: &str) -> Value {
        json!({"id":id,"username":name,"_waptusers_name":name,"_waptusers_id":id+10,
          "acls":{"admin":false,"view":true,"edit_base_package":[PRIVATE],"future_right":PRIVATE},
          "signature":null,"created_on":"2025-03-02 12:22:00","created_by":"admin",
          "_waptusers_user_fingerprint":PRIVATE,"_waptusers_user_fingerprint_sha1":PRIVATE,
          "_waptusers_user_certificate":PRIVATE,"_has_otp":false,"_waptusers_description":PRIVATE})
    }
    fn init(data: &Value) -> Permissions {
        let mut p = Permissions::default();
        let list = p
            .run(&json!({"op":"PermissionsList"}), OWNER, |u, b| {
                assert_eq!(u, ENDPOINT);
                assert_eq!(b, None);
                Ok(data.clone())
            })
            .unwrap();
        assert!(!list.to_string().contains(PRIVATE));
        p
    }
    fn preview(p: &mut Permissions, changes: Value) -> Result<Value, String> {
        p.run(
            &json!({"op":"PermissionsPreview","id":1,"changes":changes}),
            OWNER,
            |_, _| panic!(),
        )
    }
    fn approval(p: &mut Permissions, changes: Value) -> Value {
        let r = preview(p, changes).unwrap();
        assert!(!r.to_string().contains(PRIVATE));
        assert_eq!(r["diff"].as_array().unwrap().len(), 1);
        assert!(r["effects"][0].is_string() && r["untouched"][0].is_string());
        assert!(matches!(r["expires"].as_u64(), Some(170..=180)), "{}", r["expires"]);
        json!({"op":"PermissionsApply","token":r["token"],"answer":"alice","changes":{"admin":true},"username":"intrus"})
    }
    #[test]
    fn protected_accounts_and_signed_acl() {
        for name in ["Moi", "moi@example.org", "DOMAINE\\moi", "*"] {
            assert!(preview(&mut init(&json!([row(1, name)])), json!({"view":false})).is_err())
        }
        for (field, val) in [
            ("signature", json!("sig")),
            ("is_role", json!(false)),
            ("_waptusers_name", json!("other")),
            ("_waptusers_id", Value::Null),
            ("_waptusers_user_fingerprint", json!("admin")),
        ] {
            let mut r = row(1, "alice");
            r[field] = val;
            assert!(preview(&mut init(&json!([r])), json!({"view":false})).is_err())
        }
        let mut r = row(1, "alice");
        r.as_object_mut()
            .unwrap()
            .remove("_waptusers_user_certificate");
        assert!(preview(&mut init(&json!([r])), json!({"view":false})).is_err());
    }
    #[test]
    fn refused_changes_and_last_admin() {
        let mut r = row(1, "alice");
        r["acls"]["admin"] = json!(true);
        let mut p = init(&json!([r]));
        for changes in [
            json!({"admin":false}),
            json!({"edit_base_package":true}),
            json!({"view":true}),
            json!({"edit_repo_rules":["abc"]}),
            json!({"unknown":true}),
            json!({"_update_status":3}),
        ] {
            assert!(preview(&mut p, changes).is_err())
        }
        let mut b = row(2, "bob");
        b["acls"]["admin"] = json!(true);
        let mut p = init(&json!([r, b]));
        let request = approval(&mut p, json!({"admin":false}));
        assert!(p
            .run(&request, OWNER, |_, body| {
                assert!(body.is_none());
                Ok(json!([r]))
            })
            .is_err());
    }
    #[test]
    fn full_roundtrip_and_no_replay() {
        let mut users = json!([row(1, "alice")]);
        let mut p = init(&users);
        let request = approval(&mut p, json!({"view":false}));
        let mut steps = 0;
        let result = p
            .run(&request, OWNER, |url, body| {
                assert_eq!(url, ENDPOINT);
                steps += 1;
                if let Some(patch) = body {
                    assert_eq!(steps, 2);
                    assert_eq!(patch.as_array().unwrap().len(), 1);
                    let r = &patch[0];
                    assert_eq!(r["id"], 1);
                    assert_eq!(r["_update_status"], 1);
                    assert_eq!(r["username"], "alice");
                    assert_eq!(r["updated_by"], OWNER);
                    assert_eq!(r["acls"]["view"], false);
                    assert_eq!(r["acls"]["admin"], false);
                    assert_eq!(r["acls"]["future_right"], PRIVATE);
                    assert_eq!(r["acls"]["edit_base_package"], json!([PRIVATE]));
                    for key in CERT_FIELDS {
                        assert_eq!(r[key], PRIVATE)
                    }
                    assert!(r.get("_waptusers_description").is_none());
                    users[0]["acls"] = r["acls"].clone();
                    users[0]["updated_on"] = r["updated_on"].clone();
                    return Ok(json!({"1":1}));
                }
                Ok(users.clone())
            })
            .unwrap();
        assert_eq!(steps, 3);
        assert_eq!(result["accounts"][0]["rights"]["view"], "deny");
        assert!(!result.to_string().contains(PRIVATE));
        assert!(p.run(&request, OWNER, |_, _| panic!()).is_err())
    }
    #[test]
    fn otp_and_concurrent_changes_block_post() {
        let users = json!([row(1, "alice")]);
        let mut p = init(&users);
        let request = approval(&mut p, json!({"admin":true}));
        assert!(p
            .run(&request, OWNER, |u, b| {
                assert_eq!(u, CONFIG);
                assert!(b.is_none());
                Ok(json!({"require_totp_for_admin":true}))
            })
            .is_err());
        let mut p = init(&users);
        let request = approval(&mut p, json!({"run_report":true}));
        let mut current = users.clone();
        current[0]["_waptusers_user_certificate"] = json!("nouveau");
        assert!(p
            .run(&request, OWNER, |_, b| {
                assert!(b.is_none());
                Ok(current.clone())
            })
            .is_err())
    }
    #[test]
    fn mismatch_after_post_fails_closed() {
        let users = json!([row(1, "alice")]);
        let mut p = init(&users);
        let request = approval(&mut p, json!({"view":false}));
        let mut writes = 0;
        let error = p
            .run(&request, OWNER, |_, b| {
                if b.is_some() {
                    writes += 1;
                    Ok(json!({"1":1}))
                } else {
                    Ok(users.clone())
                }
            })
            .unwrap_err();
        assert_eq!(error, UNKNOWN);
        assert_eq!(writes, 1);
    }
    #[test]
    fn masquer_annule_l_apercu_des_droits() {
        let users = json!([row(1, "alice")]);
        let mut p = init(&users);
        let request = approval(&mut p, json!({"view":false}));
        p.cancel();
        assert!(p.run(&request, OWNER, |_, _| panic!()).is_err());
    }
    #[test]
    fn unverified_or_expired_confirmation_rejected() {
        let users = json!([row(1, "alice")]);
        for mode in 0..4 {
            let mut p = init(&users);
            let mut request = approval(&mut p, json!({"view":false}));
            match mode {
                0 => request["answer"] = json!("Bob"),
                1 => request["token"] = json!("erreur"),
                2 => p.pending.as_mut().unwrap().created -= std::time::Duration::from_secs(181),
                _ => {}
            }
            let error = p
                .run(
                    &request,
                    if mode == 3 { "bob" } else { OWNER },
                    |_, _| panic!(),
                )
                .unwrap_err();
            assert_eq!(error.starts_with("Confirmation expirée"), mode == 2, "{error}");
        }
    }
}
