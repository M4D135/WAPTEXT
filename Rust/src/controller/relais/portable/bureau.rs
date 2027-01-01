//! Test du ZIP compilé séparément. Exclusivement sur une machine Windows
//! éphémère, avec un profil vierge et le serveur HTTPS local du test.
//! Aucune entrée globale. Les deux boîtes sont celles des seuls enfants du test.
use super::{parc, resultat};
use serde_json::{json, Value};
use std::{
    env, fs,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::{w, BSTR, PCWSTR},
    Win32::{
        Foundation::HWND,
        System::Com::{
            CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
        },
        UI::{Accessibility::*, WindowsAndMessaging::*},
    },
};

struct App(Child);
impl Drop for App {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn attendre<T>(etape: &str, mut action: impl FnMut() -> Option<T>) -> T {
    let debut = Instant::now();
    loop {
        if let Some(valeur) = action() {
            return valeur;
        }
        assert!(
            debut.elapsed() < Duration::from_secs(45),
            "Indisponible · {etape}"
        );
        thread::sleep(Duration::from_millis(180));
    }
}

impl App {
    fn lancer(dir: &Path) -> Self {
        let exe = dir.join("WAPTEXT.exe");
        let p = Command::new(exe)
            .current_dir(dir)
            .arg("--relais-stdio-v1")
            .env("LOCALAPPDATA", dir.join("session"))
            .env(
                "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
                "--force-renderer-accessibility",
            )
            .env("WEBVIEW2_USER_DATA_FOLDER", dir.join("webview-test"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        Self(p)
    }
    fn fenetre(&self, classe: PCWSTR, titre: PCWSTR) -> HWND {
        attendre("fenêtre du processus enfant", || unsafe {
            let h = FindWindowW(classe, titre).ok()?;
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            (pid == self.0.id()).then_some(h)
        })
    }
    fn consentement(&self, ui: &IUIAutomation, accord: bool) {
        let h = self.fenetre(w!("#32770"), w!("WAPTEXT · Liaison locale"));
        unsafe {
            let ctrl = GetDlgItem(Some(h), if accord { IDYES } else { IDNO }.0).unwrap();
            let b = ui.ElementFromHandle(ctrl).unwrap();
            assert_eq!(b.CurrentProcessId().unwrap() as u32, self.0.id());
            invoquer(&b);
        }
    }
    fn reponses(&mut self) -> Receiver<Value> {
        let out = self.0.stdout.take().unwrap();
        let (tx, rx) = mpsc::sync_channel(5);
        thread::spawn(move || {
            let mut stream = BufReader::new(out);
            loop {
                let mut bytes = Vec::new();
                if stream.read_until(b'\n', &mut bytes).unwrap() == 0 {
                    break;
                }
                assert!(bytes.len() <= super::super::LIMIT && bytes.last() == Some(&b'\n'));
                let value = serde_json::from_slice(&bytes).unwrap();
                if tx.send(value).is_err() {
                    break;
                }
            }
        });
        rx
    }
}

fn invoquer(e: &IUIAutomationElement) {
    unsafe {
        if let Ok(action) = e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
        {
            action.Invoke().unwrap();
        } else {
            let choix: IUIAutomationTogglePattern =
                e.GetCurrentPatternAs(UIA_TogglePatternId).unwrap();
            choix.Toggle().unwrap();
        }
    }
}

struct Page {
    racine: IUIAutomationElement,
    tout: IUIAutomationCondition,
}
impl Page {
    fn controler(&self, id: &str) -> Option<IUIAutomationElement> {
        unsafe {
            let elems = self
                .racine
                .FindAll(TreeScope_Descendants, &self.tout)
                .ok()?;
            let mut candidat = None;
            let mut nombre = 0;
            for i in 0..elems.Length().ok()? {
                let Ok(el) = elems.GetElement(i) else {
                    continue;
                };
                if !el.CurrentIsEnabled().is_ok_and(|v| v.as_bool()) {
                    continue;
                }
                if el.CurrentAutomationId().is_ok_and(|v| v.to_string() == id) {
                    return Some(el);
                }
                // Certains moteurs WebView2 exposent uniquement le nom et le rôle.
                // Dans ce cas, ne retenir qu'une correspondance non ambiguë.
                let Ok(role) = el.CurrentControlType() else {
                    continue;
                };
                let Ok(nom) = el.CurrentName() else { continue };
                let nom = nom.to_string();
                let correspond = match id {
                    "apiOpen" => {
                        role == UIA_ButtonControlTypeId && nom.starts_with("Connexion WAPT")
                    }
                    "apiManual" => role == UIA_ButtonControlTypeId && nom == "Mot de passe",
                    "apiUser" => role == UIA_EditControlTypeId && nom == "Compte WAPT",
                    "apiPass" => {
                        role == UIA_EditControlTypeId
                            && nom == "Mot de passe"
                            && el.CurrentIsPassword().is_ok_and(|p| p.as_bool())
                    }
                    "apiSubmit" => role == UIA_ButtonControlTypeId && nom == "Se connecter",
                    _ => false,
                };
                if correspond {
                    candidat = Some(el);
                    nombre += 1;
                }
            }
            candidat.filter(|_| nombre == 1)
        }
    }
    fn element(&self, id: &str) -> IUIAutomationElement {
        attendre(id, || self.controler(id))
    }
    fn ecrire(&self, id: &str, texte: &str) {
        unsafe {
            let el = self.element(id);
            let saisie: IUIAutomationValuePattern =
                el.GetCurrentPatternAs(UIA_ValuePatternId).unwrap();
            assert!(!saisie.CurrentIsReadOnly().unwrap().as_bool());
            saisie.SetValue(&BSTR::from(texte)).unwrap();
        }
    }
    fn serveur(&self, origine: &str) -> bool {
        unsafe {
            let Ok(elems) = self.racine.FindAll(TreeScope_Descendants, &self.tout) else {
                return false;
            };
            (0..elems.Length().unwrap_or_default()).any(|i| {
                elems
                    .GetElement(i)
                    .and_then(|e| e.CurrentName())
                    .is_ok_and(|v| v.to_string() == origine)
            })
        }
    }
}

#[test]
#[ignore = "Réservé au bureau jetable avec archive DEV vérifiée"]
fn zip_et_liaison() {
    assert_eq!(env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
    assert_eq!(
        env::var("RUNNER_ENVIRONMENT").as_deref(),
        Ok("github-hosted")
    );
    assert_eq!(
        env::var("GITHUB_REPOSITORY").as_deref(),
        Ok("M4D135/WAPTEXT")
    );
    let dir = std::path::PathBuf::from(env::var_os("RUNNER_TEMP").unwrap()).join("wx-liaison-zip");
    assert!(dir.is_absolute() && dir.join("WAPTEXT.exe").is_file());
    assert_eq!(
        fs::read(dir.join("WAPTEXT.portable")).unwrap(),
        b"WAPTEXT-Portable-1\n"
    );
    assert!(!dir.join("WAPTEXT-Master.json").exists());
    let session = dir.join("session");
    fs::create_dir(&session).unwrap();
    let profil = session.join("DEMO00-WaptExternalTools").join("Profil");
    fs::create_dir_all(&profil).unwrap();
    let srv = parc();
    assert!(srv.origin.starts_with("https://127.0.0.1:"));
    let pem = profil.join("publique.pem");
    fs::write(&pem, &srv.pem).unwrap();
    let ini = profil.join("waptconsole.ini");
    let reglages=format!("[global]\r\nwapt_server={}\r\nverify_cert={}\r\nuse_kerberos=True\r\nservice_auth_type=waptserver-ldap\r\n",srv.origin,pem.display());
    fs::write(&ini, reglages.as_bytes()).unwrap();
    let ui: IUIAutomation = unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
        CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap()
    };
    {
        let mut refus = App::lancer(&dir);
        let rx = refus.reponses();
        refus.consentement(&ui, false);
        assert!(matches!(
            rx.recv_timeout(Duration::from_secs(10)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        ));
        assert!(refus.0.wait().unwrap().success());
        println!("Refus Windows vérifié, aucune trame");
    }
    let mut app = App::lancer(&dir);
    let rx = app.reponses();
    app.consentement(&ui, true);
    let h = app.fenetre(w!("DEMO00.WAPTEXT.WebView2"), PCWSTR::null());
    let page = unsafe {
        Page {
            racine: ui.ElementFromHandle(h).unwrap(),
            tout: ui.CreateTrueCondition().unwrap(),
        }
    };
    attendre("ouverture de la console", || {
        page.controler("apiOpen")
            .or_else(|| page.controler("apiUser"))
    });
    if page.controler("apiUser").is_none() {
        invoquer(&page.element("apiOpen"));
    }
    attendre("serveur de recette", || {
        page.serveur(&srv.origin).then_some(())
    });
    if let Some(b) = page.controler("apiManual") {
        invoquer(&b);
    }
    page.element("apiPass");
    assert!(matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty)));
    assert_eq!(fs::read(&ini).unwrap(), reglages.as_bytes());
    assert!(page.serveur(&srv.origin));
    page.ecrire("apiUser", "pilote");
    page.ecrire("apiPass", "fictif");
    invoquer(&page.element("apiSubmit"));
    let lire = || {
        rx.recv_timeout(Duration::from_secs(35))
            .expect("Trame attendue")
    };
    let link = lire();
    assert_eq!(link["op"], "link");
    assert_eq!(link["source"]["app"], "WAPTEXT");
    assert_eq!(link["source"]["reference"], "inventory");
    let rev = link["source"]["revision"].as_u64().unwrap();
    assert!(rev > 0);
    let login = lire();
    assert_eq!(login["op"], "login");
    assert_eq!(login["revision"], rev);
    assert_eq!(login["role"], "lecture");
    let catalog = lire();
    assert_eq!(catalog["op"], "catalog");
    assert_eq!(catalog["revision"], rev);
    assert_eq!(catalog["commands"].as_array().unwrap().len(), 3);
    println!("Accord et relevé fictif vérifiés, catalogue de trois commandes");
    let mut appeler = |id: u64, name: &str| {
        let appel = json!({"v":1,"id":id,"op":"call","revision":rev,"name":name,"args":{}});
        writeln!(app.0.stdin.as_mut().unwrap(), "{appel}").unwrap();
        lire()
    };
    for (i, (name, _)) in crate::lectures::COMMANDS.iter().enumerate() {
        let cmd = &catalog["commands"][i];
        assert_eq!(cmd["name"], *name);
        assert_eq!(cmd["effect"], "read");
        assert_eq!(cmd["params"], json!({}));
        let id = i as u64 + 1;
        let r = appeler(id, name);
        assert_eq!(r["op"], "result");
        assert!(r["ok"] == true && r["id"] == id && r["revision"] == rev);
        resultat(name, &r["value"]);
        println!("Lecture {name} vérifiée");
    }
    fs::rename(&ini, profil.join("profil-retire.ini")).unwrap();
    assert_eq!(appeler(4, "inventory.count"), json!({"v":1,"op":"revoke"}));
    println!("Profil retiré, révocation vérifiée");
    drop(app);
    let appels = srv.requests();
    assert_eq!(appels.len(), 2);
    assert!(appels[0].starts_with("POST /api/v3/login "));
    assert!(appels[1].starts_with("GET /api/v1/hosts?"));
    println!("Deux requêtes HTTPS locales, aucune pour les commandes Relais");
}
