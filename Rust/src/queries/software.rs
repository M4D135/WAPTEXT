//! Inventaire WAPT, indépendant des paquets déployés et du registre distant.
//! La projection explicite de 2.7 demande le libellé calculé par le serveur.
//! Les anciennes versions peuvent ignorer columns et renvoyer leur propre sélection.
use super::*;

pub(super) const COLUMNS: &str = "id,name,version,publisher,install_date,normalized_name,package";
const BASIC: &str = "name,version,publisher,install_date";
const FIELD: &str = "installed_softwares";

fn column<'a>(row: &'a Value, aliases: &[&str]) -> Option<&'a Value> {
    let obj = row.as_object()?;
    for name in aliases {
        if let Some(value) = obj.get(*name).filter(|v| !displayed(v).is_empty()) {
            return Some(value);
        }
        for (key, value) in obj {
            let key = key.trim();
            let key = match key.split_once(['.', '/']) {
                Some((prefix, field))
                    if ["hostsoftwares", "installed_softwares", "software"]
                        .iter()
                        .any(|k| prefix.eq_ignore_ascii_case(k)) =>
                {
                    field
                }
                Some(_) => continue,
                None => key,
            };
            if key.eq_ignore_ascii_case(name) && !displayed(value).is_empty() {
                return Some(value);
            }
        }
    }
    None
}

fn project(row: &Value) -> Option<Value> {
    let nested = [
        "software",
        "installed_software",
        "hostsoftwares",
        "HostSoftwares",
    ]
    .iter()
    .find_map(|k| row.get(*k).filter(|v| v.is_object()));
    let get = |fields: &[&str]| {
        column(row, fields)
            .or_else(|| nested.and_then(|v| column(v, fields)))
            .unwrap_or(&Value::Null)
    };
    let normalized = equipment::plain(get(&["normalized_name", "NormalizedName"]));
    let package = displayed(get(&["package", "package_name"]));
    let valid_package = package.len() <= 255
        && !package.is_empty()
        && package
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.+".contains(&c));
    let mut name = displayed(get(&[
        "name",
        "display_name",
        "DisplayName",
        "software_name",
        "SoftwareName",
    ]));
    if name.is_empty() {
        name = normalized.clone();
    }
    let mut result = json!({
        "name":name,
        "version":displayed(get(&["version","display_version","DisplayVersion","software_version","SoftwareVersion"])),
        "status":displayed(get(&["publisher","vendor","software_publisher","SoftwarePublisher"]))
    });
    let date = equipment::date(get(&["install_date", "InstallDate"]));
    if !date.is_empty() {
        result["date"] = json!(date);
    }
    if !normalized.is_empty() {
        result["normalized"] = json!(normalized);
    }
    if valid_package {
        result["package"] = Value::String(package);
        if result["name"] == "" {
            result["name"] = json!(format!("Paquet · {}", text(&result["package"])));
        }
    }
    (result["name"] != "").then_some(result)
}

// Une clé de registre peut être associée à plusieurs paquets. Seul l'identifiant
// de la ligne logicielle permet de regrouper les résultats d'une telle jointure.
fn project_all(rows: Vec<Value>, uid: &str) -> Result<(Vec<Value>, usize), String> {
    let mut out: Vec<Value> = Vec::new();
    let mut ids = HashMap::<u64, usize>::new();
    let mut ignored = 0;
    for row in rows {
        for witness in ["host_id", "host_uuid", "host.uuid"] {
            let v = &row[witness];
            if !v.is_null() && !v.as_str().is_some_and(|s| s.eq_ignore_ascii_case(uid)) {
                return Err("Inventaire logiciel d’un autre poste. Actualisez le parc.".into());
            }
        }
        let Some(item) = project(&row) else {
            ignored += 1;
            continue;
        };
        if let Some(id) = row["id"].as_u64().filter(|n| *n > 0) {
            if let Some(pos) = ids.get(&id) {
                let first = &mut out[*pos];
                if ["name", "version", "status", "date", "normalized"]
                    .iter()
                    .all(|k| first[*k] == item[*k])
                {
                    let package = text(&item["package"]);
                    if !package.is_empty() {
                        let previous = text(&first["package"]);
                        if !previous.split(", ").any(|p| p == package) {
                            first["package"] = json!(if previous.is_empty() {
                                package
                            } else {
                                format!("{previous}, {package}")
                            });
                        }
                    }
                    continue;
                }
            } else {
                ids.insert(id, out.len());
            }
        }
        out.push(item);
    }
    Ok((out, ignored))
}

pub(super) fn load(reader: &mut Reader<'_>, uid: &str) -> Data {
    let base = format!("/api/v1/host_data?uuid={}&field={FIELD}", encoded(uid));
    let mut unreadable = 0;
    for columns in [COLUMNS, BASIC, ""] {
        let path = if columns.is_empty() {
            base.clone()
        } else {
            format!("{base}&columns={columns}")
        };
        let (status, body) = reader.fetch(&path)?;
        if !columns.is_empty() && matches!(status, 400 | 422) {
            continue;
        }
        let reply = decode(status, body)?;
        let rows = table(reply.data, Some(FIELD))?.rows;
        let count = rows.len();
        let (items, ignored) = project_all(rows, uid)?;
        if items.is_empty() && (count > 0 || reply.total > 0 || reply.more || unreadable > 0) {
            unreadable = unreadable.max(count).max(reply.total);
            if columns == COLUMNS {
                continue;
            }
            if unreadable == 0 {
                return Err("Inventaire logiciel incomplet. Actualisez la fiche du poste.".into());
            }
            return Err(format!("Inventaire logiciel illisible · {unreadable} lignes annoncées sans nom exploitable. Vérifiez le dernier inventaire de l’agent dans WAPT."));
        }
        if ignored > 0 {
            reader.warnings.push(format!(
                "{ignored} lignes sans libellé exploitable écartées de l’inventaire logiciel."
            ));
        }
        if reply.more || reply.total > count {
            reader.warnings.push(format!(
                "Inventaire logiciel partiel · {count} lignes reçues."
            ));
        }
        if columns != COLUMNS && !items.is_empty() {
            reader.warnings.push(
                "Inventaire logiciel en mode de compatibilité. Certaines colonnes peuvent manquer."
                    .into(),
            );
        }
        return Ok(json!({"uuid":uid,"packages":items}));
    }
    Err(INVALID.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(mut serve: impl FnMut(&str) -> (u16, Value)) -> Data {
        let mut q = Queries::default();
        q.by_id.insert("one".into(), Some("demo".into()));
        q.run(&json!({"op":"software","uuid":"one"}), |uri| {
            assert!(uri.starts_with("/api/v1/host_data?uuid=one&field=installed_softwares"));
            let (status, data) = serve(uri);
            Ok(json!({"http_status":status,"content":{"success":true,"result":data}}))
        })
    }

    #[test]
    fn explicit_columns_restore_names_and_keep_private_fields_out() {
        let result=run(|uri|{
            assert!(uri.ends_with("columns=id,name,version,publisher,install_date,normalized_name,package"));
            let rows=(0..180).map(|i|json!({"id":i+1,"name":format!("Produit {i}"),"version":2,"publisher":"Démo","key":"privé","uninstall_string":"privé","install_location":"privé"})).collect::<Vec<_>>();
            (200,json!(rows))
        }).unwrap();
        assert_eq!(result["packages"].as_array().unwrap().len(), 180);
        assert_eq!(
            result["packages"][179],
            json!({"name":"Produit 179","version":"2","status":"Démo"})
        );
        assert!(!result.to_string().contains("privé"));
        assert_eq!(result["warning"], "");
    }
    #[test]
    fn preserves_installations_and_groups_packages_only_on_positive_row_id() {
        let data=run(|_|(200,json!([
            {"id":5,"name":"Éditeur","package":"demo-app"},
            {"id":5,"name":"Éditeur","package":"demo-extras"},
            {"id":6,"name":"Éditeur","package":"demo-app"},
            {"id":5,"name":"Éditeur","package":"demo-app"},
            {"name":"Éditeur"},{"name":"Éditeur"},
            {"software":{"DisplayName":"Prog","DisplayVersion":"1","Publisher":"Société"}},
            {"hostsoftwares.NAME":"Autre","hostsoftwares.version":"2","hostsoftwares.publisher":"Groupe"},
            {"normalized_name":"Produit normalisé"},
            {"uninstall_string":"privé","key":"privé","host.name":"privé","id":9}
        ]))).unwrap();
        assert_eq!(data["packages"].as_array().unwrap().len(), 7);
        assert_eq!(data["packages"][0]["package"], "demo-app, demo-extras");
        assert_eq!(data["packages"][4]["name"], "Prog");
        assert_eq!(data["packages"][5]["status"], "Groupe");
        assert_eq!(data["packages"][6]["name"], "Produit normalisé");
        assert!(!data.to_string().contains("privé"));
        assert!(text(&data["warning"]).contains("écartées"));
    }
    #[test]
    fn retries_only_a_projection_error_and_never_treats_an_unreadable_list_as_empty() {
        for status in [200, 400, 422] {
            let mut calls = 0;
            let data = run(|path| {
                calls += 1;
                if calls == 1 {
                    return (status, json!([{}]));
                }
                assert!(path.ends_with(BASIC));
                (
                    200,
                    json!([
                        ["NAME", "VERSION", "PUBLISHER"],
                        ["Prog", "2", "Entreprise"]
                    ]),
                )
            })
            .unwrap();
            assert_eq!(calls, 2);
            assert_eq!(data["packages"][0]["name"], "Prog");
        }
        for status in [401, 403, 429, 500] {
            let mut calls = 0;
            assert!(run(|_| {
                calls += 1;
                (status, json!([]))
            })
            .is_err());
            assert_eq!(calls, 1);
        }
        assert!(run(|_| (200, json!([{"host_id":"autre","name":"Inconnu"}]))).is_err());
        let err =
            run(|_| (200, json!(vec![json!({"uninstall_string":"privé"}); 180]))).unwrap_err();
        assert!(err.contains("180") && !err.contains("privé"));
        let empty = run(|_| (200, json!([]))).unwrap();
        assert_eq!(empty["packages"], json!([]));
    }
}
