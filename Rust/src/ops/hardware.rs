//! Complément WMI volontaire du relevé WAPT. Le nom DNS provient uniquement
//! de la fiche du serveur retenue par UUID et révision, jamais d'une adresse
//! ou d'une requête fournie par la WebView.
use super::*;

const TARGET: &str = "Choisissez une seule fiche WAPT avec un nom DNS complet et un UUID uniques.";
const STALE: &str = "Le parc a changé. Sélectionnez de nouveau le poste.";
const CPU: &str = "SELECT Name,NumberOfCores,NumberOfLogicalProcessors FROM Win32_Processor";
const DISK: &str = "SELECT DeviceID,Size,FreeSpace FROM Win32_LogicalDisk WHERE DriveType=3";

/// L’assistance et le Bureau à distance suivent la même règle : une fiche unique, jamais un nom seul.
pub(crate) fn hardware_request(v: &Value, hosts: &[Value], revision: u64) -> Res<Value> {
    if revision == 0 || v["revision"].as_u64() != Some(revision) {
        return Err(STALE.into());
    }
    let action = crate::string(&v["action"]);
    if !matches!(action, "LiveHardware" | "RemoteAssist" | "RemoteDesktop")
        || !v.as_object().is_some_and(|map| {
            map.keys()
                .all(|k| matches!(k.as_str(), "action" | "target" | "uuid" | "revision"))
        })
    {
        return Err(TARGET.into());
    }
    let uuid = crate::string(&v["uuid"]);
    let dns = validate(&record_dns(uuid, crate::string(&v["target"]), hosts)?)?;
    Ok(json!({"action":action,"uuid":uuid,"revision":revision,"target":dns}))
}

// Résolution WAPT commune aux lectures et à la simulation hors domaine.
// Une action Windows impose en plus validate (domaine et poste distant).
pub(crate) fn record_dns(uuid: &str, requested: &str, hosts: &[Value]) -> Res<String> {
    if uuid.is_empty() || uuid.len() > 160 || uuid.bytes().any(|b| !b.is_ascii_graphic()) {
        return Err(TARGET.into());
    }
    let mut matches = hosts
        .iter()
        .filter(|h| crate::string(&h["uuid"]).trim().eq_ignore_ascii_case(uuid));
    let host = matches.next().ok_or(TARGET)?;
    if matches.next().is_some()
        || host["uuidIssue"].is_string()
        || crate::string(&host["uuid"]).trim() != uuid
    {
        return Err(TARGET.into());
    }
    let name = crate::string(&host["name"]).trim();
    let fqdn = crate::string(&host["fqdn"]).trim();
    if name.is_empty()
        || fqdn.is_empty()
        || [name, fqdn, requested]
            .iter()
            .any(|s| s.contains(['{', '}']))
    {
        return Err(TARGET.into());
    }
    let (dns, _) = resolve(name, fqdn, "");
    if !dns.contains('.')
        || !dns.eq_ignore_ascii_case(requested.strip_suffix('.').unwrap_or(requested))
    {
        return Err(TARGET.into());
    }
    // Deux enregistrements associés au même nom, même avec deux UUID, ne
    // permettent pas d'attester la correspondance avec le poste Windows.
    if hosts.iter().any(|other| {
        !std::ptr::eq(other, host)
            && ["name", "fqdn"]
                .iter()
                .any(|&k| short(crate::string(&other[k]).trim()).eq_ignore_ascii_case(short(&dns)))
    }) {
        return Err(TARGET.into());
    }
    Ok(dns)
}

pub(super) fn read(c: &dyn Cim, name: &str, v: &Value, stop: Stop<'_>) -> Res<Value> {
    check(stop)?;
    let (os, pc) = machine_identity(c, name, true)?;
    check(stop)?;
    let cpus = c.query(CPU, 33)?;
    check(stop)?;
    let drives = c.query(DISK, 33)?;
    check(stop)?;
    let processors = cpus
        .iter()
        .take(32)
        .map(|p| {
            json!({
                "name":p.text("Name"),"cores":p.num("NumberOfCores"),
                "threads":p.num("NumberOfLogicalProcessors")
            })
        })
        .collect::<Vec<_>>();
    let volumes = drives
        .iter()
        .take(32)
        .map(|d| {
            let capacity = d.num("Size").filter(|&n| n > 0);
            let free = d
                .num("FreeSpace")
                .filter(|&n| capacity.is_some_and(|c| n <= c));
            json!({"drive":d.text("DeviceID"),"size":capacity,"free":free,
            "system":!os.raw("SystemDrive").is_empty() && d.is("DeviceID", os.raw("SystemDrive"))})
        })
        .collect::<Vec<_>>();
    // TotalVisibleMemorySize et FreePhysicalMemory sont en Kio, contrairement
    // à TotalPhysicalMemory et aux champs des lecteurs logiques.
    let bytes = |field| os.num(field).and_then(|n| n.checked_mul(1024));
    let visible = bytes("TotalVisibleMemorySize").filter(|&n| n > 0);
    let available =
        bytes("FreePhysicalMemory").filter(|&n| visible.is_some_and(|total| n <= total));
    Ok(
        json!({"uuid":v["uuid"],"revision":v["revision"],"target":name,
        "stamp":stamp(OffsetDateTime::now_utc()),
        "os":os.text("Caption"),"build":os.text("BuildNumber"),
        "boot":os.time("LastBootUpTime").map(stamp),
        "manufacturer":pc.text("Manufacturer"),"model":pc.text("Model"),
        "physical":pc.num("TotalPhysicalMemory").filter(|&n|n>0),
        "visible":visible,"available":available,"processors":processors,"volumes":volumes,
        "truncated":cpus.len()>32 || drives.len()>32,
        "message":"Lecture WMI terminée. Le relevé WAPT est conservé."}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    fn request() -> Value {
        json!({"action":"LiveHardware","target":"PC-WMI.wxdemo.local","uuid":"abc","revision":7})
    }
    fn host() -> Value {
        json!({"name":"PC-WMI","fqdn":"pc-wmi.wxdemo.local.","uuid":"abc"})
    }
    #[test]
    fn only_a_current_unambiguous_remote_wapt_record() {
        let v = request();
        let data = hardware_request(&v, &[host()], 7).unwrap();
        assert_eq!(data["target"], "pc-wmi.wxdemo.local");
        assert_eq!(data["uuid"], "abc");
        for action in ["RemoteAssist", "RemoteDesktop"] {
            let mut remote = v.clone();
            remote["action"] = json!(action);
            let checked = hardware_request(&remote, &[host()], 7).unwrap();
            assert_eq!((&checked["action"], &checked["target"]), (&remote["action"], &data["target"]));
            assert!(hardware_request(&remote, &[host(), host()], 7).is_err());
        }
        assert!(hardware_request(&v, &[host()], 8).is_err());
        assert!(hardware_request(&v, &[], 7).is_err());
        for issue in ["missing", "shared", "invalid"] {
            let mut record = host();
            record["uuidIssue"] = json!(issue);
            assert!(hardware_request(&v, &[record], 7).is_err());
        }
        for other in [
            json!({"uuid":"ABC","name":"PC-B"}),
            json!({"uuid":"def","name":"pc-wmi"}),
            json!({"uuid":"def","fqdn":"PC-WMI.wxdemo.local"}),
        ] {
            assert!(hardware_request(&v, &[host(), other], 7).is_err());
        }
        for (k, val) in [
            ("target", "PC-B.wxdemo.local"),
            ("target", "PC-WMI"),
            ("uuid", "def"),
            ("wql", "custom"),
            ("password", "test"),
            ("action", "Diagnostic"),
        ] {
            let mut bad = v.clone();
            bad[k] = json!(val);
            assert!(hardware_request(&bad, &[host()], 7).is_err());
        }
        for dns in [
            "localhost.wxdemo.local",
            "10.0.0.1",
            "pc-wmi.invalid",
            "pc-wmi",
            "{pc-wmi.wxdemo.local}",
            "pc-wmi.wxdemo.local/other",
        ] {
            let mut r = request();
            r["target"] = json!(dns);
            let record = json!({"name":short(dns),"fqdn":dns,"uuid":"abc"});
            assert!(hardware_request(&r, &[record], 7).is_err());
        }
    }

    struct Fake {
        mismatch: bool,
        calls: Cell<usize>,
    }
    impl Cim for Fake {
        fn query(&self, q: &str, limit: usize) -> Res<Vec<Row>> {
            assert!(!q.contains("UserName"));
            self.calls.set(self.calls.get() + 1);
            let r = match q {
                CPU => row(&[
                    ("Name", "Test\u{202e} CPU"),
                    ("NumberOfCores", "4"),
                    ("NumberOfLogicalProcessors", "8"),
                ]),
                DISK => {
                    assert_eq!(limit, 33);
                    return Ok(vec![
                        row(&[("DeviceID", "C:"), ("Size", "1024"), ("FreeSpace", "512")]),
                        row(&[("DeviceID", "D:"), ("Size", "100"), ("FreeSpace", "101")]),
                    ]);
                }
                _ if q.ends_with(" FROM Win32_OperatingSystem") => row(&[
                    ("CSName", "PC-WMI"),
                    ("Caption", "Windows 11"),
                    ("SystemDrive", "C:"),
                    ("TotalVisibleMemorySize", "4194304"),
                    ("FreePhysicalMemory", "1048576"),
                ]),
                _ if q.ends_with(" FROM Win32_ComputerSystem") => row(&[
                    ("Name", "PC-WMI"),
                    (
                        "Domain",
                        if self.mismatch {
                            "other.invalid"
                        } else {
                            "wxdemo.local"
                        },
                    ),
                    ("PartOfDomain", "True"),
                    ("TotalPhysicalMemory", "8589934592"),
                ]),
                _ => panic!("Lecture non prévue"),
            };
            Ok(vec![r])
        }
        fn invoke(&self, _: Method<'_>) -> Res<u32> {
            panic!("Aucune opération en écriture")
        }
    }
    #[test]
    fn live_hardware_fixed_queries_only_and_checked_units() {
        let fake = Fake {
            mismatch: false,
            calls: Cell::new(0),
        };
        let name = "pc-wmi.wxdemo.local";
        let result = read(&fake, name, &request(), &|| false).unwrap();
        assert_eq!(fake.calls.get(), 4);
        assert_eq!(result["physical"], 8589934592u64);
        assert_eq!(result["visible"], 4294967296u64);
        assert_eq!(result["available"], 1073741824u64);
        assert_eq!(result["processors"][0]["name"], "Test CPU");
        assert_eq!(result["volumes"][0]["system"], true);
        assert!(result["volumes"][1]["free"].is_null());
        let bad = Fake {
            mismatch: true,
            calls: Cell::new(0),
        };
        assert_eq!(
            read(&bad, name, &request(), &|| false).unwrap_err(),
            MISMATCH
        );
        assert_eq!(bad.calls.get(), 2);
        assert_eq!(read(&bad, name, &request(), &|| true).unwrap_err(), STOPPED);
        assert_eq!(bad.calls.get(), 2)
    }
}
