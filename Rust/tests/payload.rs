// Exerce le contrôle de fabrication seul, sans compiler ni lancer le setup.
#[allow(dead_code)]
#[path = "../build.rs"]
mod builder;

use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU32, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        // L’horloge rend parfois la même valeur à deux essais lancés ensemble.
        static SUITE: AtomicU32 = AtomicU32::new(0);
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!(
                "waptext-test-payload-{}-{id}-{}",
                std::process::id(),
                SUITE.fetch_add(1, Ordering::Relaxed)
            ));
        fs::create_dir(&base).unwrap();
        let result = Self(base);
        let pack = result.pack();
        fs::create_dir(&pack).unwrap();
        for dir in ["Web", "WebView2", "Aide"] {
            fs::create_dir(pack.join(dir)).unwrap();
        }
        for name in builder::FILES {
            fs::write(pack.join(name), b"demo").unwrap();
        }
        result
    }
    fn pack(&self) -> PathBuf {
        self.0.join("pack")
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn installer_includes_only_the_shipped_guides() {
    let guides = waptext::aide::files();
    let listed: Vec<_> = builder::FILES
        .into_iter()
        .filter(|name| name.starts_with("Aide/"))
        .collect();
    assert_eq!(listed, guides);
    let recipe = include_str!("../../Tests/installation-personnelle.ps1");
    let section = recipe
        .split_once("$expected = @(")
        .unwrap()
        .1
        .split_once("\n)")
        .unwrap()
        .0;
    let names: Vec<_> = section.split('\'').skip(1).step_by(2).collect();
    assert_eq!(names, builder::FILES);
}

#[test]
fn installer_requires_all_nonempty_files() {
    let fixture = Fixture::new();
    let pack = fixture.pack();
    assert_eq!(
        builder::checked_payload(&pack).unwrap(),
        pack.canonicalize().unwrap()
    );
    for name in builder::FILES {
        let file = pack.join(name);
        fs::remove_file(&file).unwrap();
        assert!(builder::checked_payload(&pack).is_err(), "{name}");
        fs::write(&file, b"").unwrap();
        assert!(builder::checked_payload(&pack).is_err(), "{name}");
        fs::write(&file, b"demo").unwrap();
    }
}

#[test]
fn installer_refuses_unlisted_files_and_directories() {
    let fixture = Fixture::new();
    let pack = fixture.pack();
    for extra in [
        "exemple.ini",
        "Web/notes.txt",
        "WebView2/test.log",
        "Aide/INATTENDU.html",
        "Aide/notes.js",
    ] {
        fs::write(pack.join(extra), b"demo").unwrap();
        assert!(builder::checked_payload(&pack).is_err(), "{extra}");
        fs::remove_file(pack.join(extra)).unwrap();
    }
    for folder in ["Web/archive", "Aide/archive"] {
        fs::create_dir(pack.join(folder)).unwrap();
        assert!(builder::checked_payload(&pack).is_err());
        fs::remove_dir(pack.join(folder)).unwrap();
    }
}

#[cfg(unix)]
#[test]
fn installer_refuses_linked_root_ancestor_directory_and_file() {
    use std::os::unix::fs::symlink;
    let fixture = Fixture::new();
    let pack = fixture.pack();
    let alias = fixture.0.join("alias");
    symlink(&pack, &alias).unwrap();
    assert!(builder::checked_payload(&alias).is_err());
    let parent = fixture.0.join("parent");
    symlink(&fixture.0, &parent).unwrap();
    assert!(builder::checked_payload(&parent.join("pack")).is_err());
    for name in ["Web", "WAPTEXT.exe", "Aide", "Aide/index.html"] {
        let original = fixture.0.join("original");
        fs::rename(pack.join(name), &original).unwrap();
        symlink(&original, pack.join(name)).unwrap();
        assert!(builder::checked_payload(&pack).is_err(), "{name}");
        fs::remove_file(pack.join(name)).unwrap();
        fs::rename(original, pack.join(name)).unwrap();
    }
}
