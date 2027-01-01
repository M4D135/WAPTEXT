//! Conversion stricte des requêtes WebView en commandes WAPT typées.
use crate::string;
use serde_json::{json, Value};
pub fn task(input: &Value, server: &str, windows_user: &str) -> Result<Value, String> {
    let op = string(&input["op"]);
    let mut v = json!({"op":op});
    match op {
        "connect" => {
            if server.is_empty() || input["server"] != server {
                return Err("Vérifiez le serveur avant la connexion.".into());
            }
            let user = string(&input["user"]);
            let sso = input["sso"] == true;
            if user.is_empty() || user.len() > 255 || user.chars().any(|c| c.is_control()) {
                return Err("Identifiant WAPT invalide.".into());
            }
            if sso {
                if user.to_lowercase() != windows_user.to_lowercase()
                    || !input["password"].as_str().unwrap_or("").is_empty()
                    || !string(&input["otp"]).is_empty()
                    || input["saved"] == true
                    || input["remember"] == true
                {
                    return Err(
                        "Pour le SSO, utilisez uniquement l’identité de la session Windows.".into(),
                    );
                }
                v = json!({"op":op,"server":server,"user":windows_user,"sso":true});
            } else {
                let pass = input["password"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .ok_or("Mot de passe absent.")?;
                v = json!({"op":op,"server":server,"user":user,"password":pass,"otp":string(&input["otp"])});
            }
        }
        "host" | "tracking" | "tasks" | "inventory" | "equipment" | "agentUsers" | "software"
        | "updates" | "wakeInfo" => v["uuid"] = input["arg"].clone(),
        "report" => v["report"] = input["arg"].clone(),
        "package" | "packageCard" => v["package"] = input["arg"].clone(),
        // Avec des postes : contrôle du dépôt. Sans eux : le dépôt seul.
        "depot" => v["uuids"] = input["arg"].clone(),
        "fleetSoftware" => v["name"] = input["arg"].clone(),
        "fleetUpdate" => v["kb"] = input["arg"].clone(),
        "serverCard" => v["card"] = input["arg"].clone(),
        "fleetAudit" => {
            v["preset"] = input["arg"]["preset"].clone();
            v["uuids"] = input["arg"]["uuids"].clone();
        }
        "fleetErrors" | "fleetCauses" => v["uuids"] = input["arg"]["uuids"].clone(),
        "probe" | "hosts" | "server" | "catalog" | "reports" | "extended" | "fleetRead" | "fleetUpdates"
        | "myRights" | "roles" => (),
        _ => return Err("Requête inconnue.".into()),
    }
    Ok(v)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn agent_users_only_accepts_a_host_reference() {
        let input = json!({"op":"agentUsers", "arg":"A", "field":"other",
            "uuid":"B", "query":"ignored","relationUsers":[{"account":"ignored"}]});
        assert_eq!(
            task(&input, "", "").unwrap(),
            json!({"op":"agentUsers","uuid":"A"})
        );
    }

    #[test]
    fn sso_is_explicit_and_never_uses_saved_password() {
        let mut i = json!({"op":"connect","user":"demo","server":"https://exemple","sso":true});
        let make = |i: &Value| task(i, "https://exemple", "Demo");
        let v = make(&i).unwrap();
        assert_eq!(v["user"], "Demo");
        assert!(v.get("password").is_none());
        for (k, v) in [
            ("saved", json!(true)),
            ("remember", json!(true)),
            ("password", json!("test")),
            ("otp", json!("001122")),
            ("user", json!("autre")),
            ("server", json!("https://autre")),
        ] {
            let mut j = i.clone();
            j[k] = v;
            assert!(make(&j).is_err());
        }
        i["sso"] = json!(false);
        assert!(make(&i).is_err());
        i["password"] = json!(" test ");
        assert_eq!(make(&i).unwrap()["password"], " test ");
    }
}
