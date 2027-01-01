use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use std::fs;

struct Fixture {
    base: PathBuf,
    root: PathBuf,
    ini: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        let base = std::env::temp_dir().join(format!("waptext été + $1 {}", io::suffix()));
        let root = base.join("WAPTEXT");
        let ini = base.join("waptconsole.ini");
        fs::create_dir(&base).unwrap();
        fs::create_dir(&root).unwrap();
        fs::write(root.join("wapt_tools.json"), commands::template()).unwrap();
        Self { base, root, ini }
    }
    fn put(&self, s: impl AsRef<[u8]>) {
        fs::write(&self.ini, s).unwrap()
    }
    fn bytes(&self) -> Vec<u8> {
        fs::read(&self.ini).unwrap()
    }
    fn doc(&self) -> Ini {
        Ini::parse(self.bytes()).unwrap()
    }
    fn menu(&self) -> String {
        String::from_utf8(STANDARD.decode(self.doc().value()).unwrap()).unwrap()
    }
    fn run(&self, op: &str) -> Result<Value> {
        apply_at(&self.root, &self.ini, op, None)
    }
    fn restore(&self, copy: &Path) -> Result<Value> {
        apply_at(&self.root, &self.ini, "restore", Some(copy))
    }
    fn saved(&self) -> usize {
        fs::read_dir(&self.base)
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|s| s == "json"))
            .count()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}
fn copy(v: &Value) -> &Path {
    Path::new(v["backup"].as_str().unwrap())
}
#[test]
fn template_matches_launch_commands() {
    let f = Fixture::new();
    for path in [
        "../build333/wapt_tools.json",
        "../DEMO00-WaptExternalTools/pack/WAPTEXT/wapt_tools.json",
    ] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
        if path.exists() {
            fs::copy(path, f.root.join("wapt_tools.json")).unwrap();
        }
        Pack::load(&f.root, true).unwrap();
    }
    f.put("[global]\n");
    f.run("replace").unwrap();
    let data: Value = serde_json::from_str(&f.menu()).unwrap();
    let rows = data.as_array().unwrap();
    assert_eq!(rows.len(), 18);
    assert_eq!(rows[1]["arguments"], "--outil Postes");
    let previous = f
        .menu()
        .replace("Postes WAPTEXT", "Liste WAPT")
        .replace("--outil Postes", "--outil Liste");
    let pack = Pack::load(&f.root, true).unwrap();
    let (_, removed, kept) = pack
        .filtered(&STANDARD.encode(previous.as_bytes()))
        .unwrap();
    assert_eq!((removed, kept), (18, 0));
    for cmd in rows {
        assert_eq!(cmd["executable"], json!(f.root.join("WAPTEXT.exe")));
        assert!(cmd["arguments"].as_str().unwrap().starts_with("--outil "));
    }
    fs::write(
        f.root.join("wapt_tools.json"),
        commands::template().replace("--outil Ping", "--outil Autre"),
    )
    .unwrap();
    assert!(f.run("replace").is_err());
}
#[test]
fn restore_exact_bytes_and_no_spurious_changes() {
    let initial = STANDARD.encode(r#"[{"name":"Autre","executable":"test.exe"}]"#);
    let s = format!(
        "[autre]\r\nencodage=été\n[gLoBaL]\r\n GRID_hosts_plugins = {initial}  \r\nreste=intact"
    );
    let mut little = vec![255, 254];
    let mut big = vec![254, 255];
    for c in s.encode_utf16() {
        little.extend(c.to_le_bytes());
        big.extend(c.to_be_bytes())
    }
    let mut bom = vec![239, 187, 191];
    bom.extend(s.as_bytes());
    for bytes in [
        s.as_bytes().to_vec(),
        s.chars().map(|c| c as u8).collect(),
        bom,
        little,
        big,
    ] {
        let f = Fixture::new();
        f.put(&bytes);
        let audit = f.run("audit").unwrap();
        assert_eq!(audit["preserved"], 1);
        assert_eq!(f.saved(), 0);
        let replace = f.run("replace").unwrap();
        assert_eq!(replace["added"], 18);
        assert_eq!(replace["removed"], 1);
        assert!(!fs::read_to_string(copy(&replace))
            .unwrap()
            .contains("reste"));
        assert_eq!(f.run("audit").unwrap()["current"], true);
        assert_eq!(f.run("replace").unwrap()["changed"], false);
        assert_eq!(f.saved(), 1);
        let restore = f.restore(copy(&replace)).unwrap();
        assert_eq!(f.bytes(), bytes);
        assert!(f.restore(copy(&replace)).is_err());
        f.restore(copy(&restore)).unwrap();
        assert_eq!(f.run("audit").unwrap()["installed"], 18);
    }
}
#[test]
fn absent_key_or_section_uninstalled_cleanly() {
    for s in [
        "[global]",
        "[global]\n[other]\nkey=abc",
        "[autre]\rvaleur=x",
        "[autre]\r\n",
        "[global]\n;comment\n",
    ] {
        let f = Fixture::new();
        f.put(s);
        let r = f.run("replace").unwrap();
        f.restore(copy(&r)).unwrap();
        assert_eq!(f.bytes(), s.as_bytes());
        f.run("replace").unwrap();
        assert_eq!(f.run("remove").unwrap()["removed"], 18);
        assert_eq!(f.bytes(), s.as_bytes());
    }
    let f = Fixture::new();
    f.put("[autre]\nlangue=fr");
    f.run("replace").unwrap();
    let mut before = f.bytes();
    before.extend(b"nouveau=oui");
    f.put(before);
    f.run("remove").unwrap();
    assert_eq!(f.bytes(), b"[autre]\nlangue=fr\n[global]\nnouveau=oui");
}
#[test]
fn remove_after_uninstall_preserves_all_nonstandard_entries() {
    let f = Fixture::new();
    f.put("[global]\n");
    f.run("replace").unwrap();
    let old = f.menu();
    let rows: Value = serde_json::from_str(&old).unwrap();
    let mut extension = rows[0].clone();
    extension["extra"] = json!({"x":false});
    let keep = format!(
        r#"{{ "name":"Ping", "executable":"tiers.exe", "id":1122334455667788990011223344556677889900 }},{}"#,
        extension
    );
    let updated = format!("{},{keep}]", old.strip_suffix(']').unwrap());
    f.put(f.doc().set(&STANDARD.encode(updated)).unwrap());
    fs::remove_dir_all(&f.root).unwrap();
    let r = f.run("remove").unwrap();
    assert_eq!(r["removed"], 18);
    assert_eq!(r["preserved"], 2);
    assert_eq!(f.menu(), format!("[{keep}]"));
    assert_eq!(f.run("remove").unwrap()["changed"], false);
}
#[test]
fn replace_unreadable_menu_and_restore_legacy_backup() {
    let f = Fixture::new();
    let old = "[global]\ngrid_hosts_plugins=malformé!";
    f.put(old);
    assert!(f.run("remove").is_err());
    let r = f.run("replace").unwrap();
    assert_eq!(r["removed"], -1);
    let p = copy(&r);
    let mut b: Value = serde_json::from_slice(&fs::read(p).unwrap()).unwrap();
    let value = b["Avant"].clone();
    b["Format"] = json!("WAPTEXT-menu-v1");
    b["Avant"] = json!("\nother=bad");
    fs::write(p, b.to_string()).unwrap();
    assert!(f.restore(p).is_err());
    b["Avant"] = value;
    b["IniPath"] = json!(f.base);
    fs::write(p, b.to_string()).unwrap();
    assert!(f.restore(p).is_err());
    b["IniPath"] = json!(f.ini);
    fs::write(p, format!("\u{feff}{b}")).unwrap();
    f.restore(p).unwrap();
    assert_eq!(f.bytes(), old.as_bytes());
}
#[test]
fn sync_once_per_deployment() {
    let f = Fixture::new();
    assert_eq!(f.run("sync").unwrap()["pending"], true);
    assert_eq!(f.run("remove").unwrap()["changed"], false);
    assert!(f.run("replace").is_err());
    let marker = f.root.join(".waptext-managed.json");
    fs::write(&marker, b"instance1").unwrap();
    f.put("[global]\n");
    assert_eq!(f.run("sync").unwrap()["changed"], true);
    f.put("[global]\ngrid_hosts_plugins=W10=");
    assert_eq!(f.run("sync").unwrap()["changed"], false);
    assert_eq!(f.menu(), "[]");
    fs::write(&marker, b"instance2").unwrap();
    assert_eq!(f.run("sync").unwrap()["changed"], true);
    f.run("remove").unwrap();
    assert_eq!(f.run("sync").unwrap()["changed"], true);
}
#[test]
fn reject_ambiguous_profiles_and_unknown_operations() {
    let f = Fixture::new();
    for s in [
        "",
        "[global]\n[GLOBAL]",
        "[global]\ngrid_hosts_plugins=aa\ngrid_hosts_plugins=bb",
        "[other]\ngrid_hosts_plugins=W10=",
        "[global]\ngrid_hosts_plugins : test",
        "[global",
        "[global]\0",
    ] {
        f.put(s);
        assert!(f.run("replace").is_err(), "{s:?}");
        assert_eq!(f.bytes(), s.as_bytes());
    }
    f.put([255, 254, 0, 0]);
    assert!(f.run("replace").is_err());
    f.put("[global]");
    assert!(f.run("restore").is_err());
    assert!(f.run("merge").is_err());
    assert_eq!(f.saved(), 0);
}
#[test]
fn duplicate_entry_fields_block_removal() {
    let f = Fixture::new();
    let encoded = STANDARD.encode(r#"[{"name":"Ping","Name":"test","executable":"x.exe"}]"#);
    f.put(format!("[global]\ngrid_hosts_plugins={encoded}"));
    assert!(f.run("remove").is_err());
    assert_eq!(f.run("replace").unwrap()["removed"], -1);
}
#[cfg(unix)]
#[test]
fn links_and_concurrent_write_block_update() {
    let f = Fixture::new();
    let outside = f.base.join("externe");
    fs::write(&outside, "[global]").unwrap();
    std::os::unix::fs::symlink(&outside, &f.ini).unwrap();
    assert!(f.run("replace").is_err());
    fs::remove_file(&f.ini).unwrap();
    fs::hard_link(&outside, &f.ini).unwrap();
    assert!(f.run("replace").is_err());
    fs::remove_file(&f.ini).unwrap();
    assert_eq!(fs::read_to_string(outside).unwrap(), "[global]");
    f.put("[global]");
    assert_eq!(
        io::atomic(&f.ini, &f.bytes(), b"test", |_| {
            f.put("concurrent");
            Ok(())
        }),
        Err(io::CHANGED.into())
    );
    assert_eq!(f.bytes(), b"concurrent");
    assert_eq!(f.saved(), 0);
}

#[test]
fn preview_lists_changes_and_backups_without_writing() {
    let f = Fixture::new();
    let own = json!({"name":"Outil maison","executable":r"C:\Demo\outil.exe","arguments":""});
    let other = json!({"name":"Autre","executable":r"C:\Demo\autre.exe","arguments":"-x","icon":3});
    let app = f.root.join("WAPTEXT.exe");
    let ping = json!({"name":"Ping du poste","executable":app,"arguments":
        "--outil Ping --poste \"{{computer_name}}\" --dns \"{computer_fqdn}\" --ip \"{ip}\""});
    let lists = json!({"name":"LAPS","executable":r"C:\Demo\laps.exe","arguments":""});
    let menu = STANDARD.encode(json!([own, other, ping, lists]).to_string());
    f.put(format!("[global]\ngrid_hosts_plugins={menu}\n"));
    let before = f.bytes();
    let v = preview(&f.root, &f.ini).unwrap();
    assert_eq!(
        (&v["current"], &v["proposed"], &v["unread"]),
        (&json!(4), &json!(18), &json!(1))
    );
    let names = |v: &Value| {
        v.as_array()
            .unwrap()
            .iter()
            .map(|r| r["name"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&v["removed"]), ["Outil maison", "Autre"]);
    assert_eq!(v["added"].as_array().unwrap().len(), 16);
    // Même programme et mêmes arguments sous un autre nom, puis même nom ailleurs.
    let pairs = v["changed"].as_array().unwrap();
    assert_eq!(pairs.len(), 2);
    assert_eq!(
        (&pairs[0]["before"]["name"], &pairs[0]["after"]["name"]),
        (&json!("Ping du poste"), &json!("Ping"))
    );
    assert_eq!(pairs[1]["before"]["program"], r"C:\Demo\laps.exe");
    assert_eq!(v["same"], json!([]));
    assert_eq!(v["copies"], json!({"rows":[],"total":0}));
    assert_eq!(f.bytes(), before);
    assert_eq!(f.saved(), 0);

    // Le remplacement confirmé ne vaut que pour le menu comparé.
    let seen = v["revision"].as_str().unwrap().to_owned();
    let write = |seen: &str| {
        operation(&f.root, &f.ini, "replace", None, f.ini.parent().unwrap(), false, Some(seen))
    };
    f.put(format!("[global]\nautre=1\ngrid_hosts_plugins={menu}\n"));
    let moved = f.bytes();
    assert_eq!(write(&seen).unwrap_err(), MOVED);
    assert_eq!((f.bytes(), f.saved()), (moved, 0));
    assert!(replace(&f.root, "").unwrap_err().contains("Comparez"));
    f.put(&before);
    assert!(v["target"].as_str().unwrap().ends_with("waptconsole.ini.menu-<date>.json"));
    write(&seen).unwrap();
    let v = preview(&f.root, &f.ini).unwrap();
    assert_eq!(v["same"].as_array().unwrap().len(), 18);
    assert_eq!(
        (&v["added"], &v["removed"], &v["changed"]),
        (&json!([]), &json!([]), &json!([]))
    );
    let row = &v["copies"]["rows"][0];
    assert_eq!(
        (&row["commands"], &row["usable"]),
        (&json!(4), &json!(true))
    );
    assert!(row["size"].as_u64().unwrap() > 0 && row["date"].as_str().unwrap().len() == 15);

    // Un fichier abîmé et un menu modifié depuis ne se restaurent pas, et le disent.
    fs::write(
        f.base
            .join("waptconsole.ini.menu-20200101-000000-000-x.json"),
        "{",
    )
    .unwrap();
    f.put("[global]\ngrid_hosts_plugins=%%%\n");
    let v = preview(&f.root, &f.ini).unwrap();
    assert!(v["unreadable"].is_string() && v["revision"].as_str().unwrap().len() == 64);
    let rows = v["copies"]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows[0]["reason"]
        .as_str()
        .unwrap()
        .contains("a changé depuis"));
    assert!(rows[1]["reason"]
        .as_str()
        .unwrap()
        .contains("Sauvegarde invalide"));
}
