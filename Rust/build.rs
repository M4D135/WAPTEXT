use std::{env, path::PathBuf, process::Command};

fn main() {
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-env-changed=WAPTEXT_PAYLOAD");
    let mut payload = String::from("const PAYLOAD:&[(&str,&[u8])]=&[\n");
    if let Some(base) = env::var_os("WAPTEXT_PAYLOAD") {
        let base = PathBuf::from(base).canonicalize().unwrap();
        println!("cargo:rerun-if-changed={}", base.display());
        let mut files = vec![];
        let mut folders = vec![base.clone()];
        while let Some(p) = folders.pop() {
            for ent in p.read_dir().unwrap() {
                let ent = ent.unwrap();
                assert!(!ent.file_type().unwrap().is_symlink());
                if ent.file_type().unwrap().is_dir() {
                    folders.push(ent.path())
                } else {
                    files.push(ent.path())
                }
            }
        }
        files.sort();
        assert!(base.join("WAPTEXT.exe").is_file() && base.join("Web/index.html").is_file());
        for p in files {
            let rel = p
                .strip_prefix(&base)
                .unwrap()
                .to_str()
                .unwrap()
                .replace('\\', "/");
            assert!(!rel.to_lowercase().ends_with("uninstall.exe"));
            payload += &format!("({:?},include_bytes!({:?})),\n", rel, p.to_str().unwrap());
        }
    }
    payload += "];\n";
    std::fs::write(dir.join("payload.rs"), payload).unwrap();
    println!("cargo:rerun-if-changed=waptext.ico");
    println!("cargo:rerun-if-changed=waptext.rc");
    println!("cargo:rerun-if-changed=waptext-cli.rc");
    let target = env::var("TARGET").unwrap();
    if !target.contains("windows") {
        return;
    }
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let gnu = target.ends_with("gnu");
    println!("cargo:rerun-if-changed=installer.rc");
    println!("cargo:rerun-if-changed=installer.manifest");
    println!("cargo:rerun-if-changed=manager.rc");
    for bin in ["waptext", "installer", "manager", "waptext-cli"] {
        let rc = format!("{bin}.rc");
        let out = dir.join(format!("{bin}.{}", if gnu { "o" } else { "res" }));
        let status = if gnu {
            let tool = env::var("WINDRES").unwrap_or_else(|_| {
                if cfg!(windows) {
                    "windres".into()
                } else {
                    "x86_64-w64-mingw32-windres".into()
                }
            });
            Command::new(tool)
                .args(["-i", &rc, "-O", "coff", "-o"])
                .arg(&out)
                .status()
        } else {
            Command::new("rc.exe")
                .args(["/nologo", "/fo"])
                .arg(&out)
                .arg(&rc)
                .status()
        };
        assert!(status
            .expect("Compilateur de ressources Windows absent")
            .success());
        println!("cargo:rustc-link-arg-bin={bin}={}", out.display());
        if !gnu && bin == "installer" {
            println!("cargo:rustc-link-arg-bin=installer=/MANIFEST:NO");
        }
    }
}
