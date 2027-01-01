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
        self.boite(ui, w!("WAPTEXT · Liaison locale"), accord)
    }
    fn boite(&self, ui: &IUIAutomation, titre: PCWSTR, accord: bool) {
        let h = self.fenetre(w!("#32770"), titre);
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
            let mut precedent = None;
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
                if let Some(titre) = id.strip_prefix("onglet-") {
                    if role == UIA_ButtonControlTypeId {
                        if nom == format!("Options de {titre}") {
                            return precedent;
                        }
                        precedent = (nom == titre).then_some(el);
                    }
                    continue;
                }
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
                    "deskArrange" => role == UIA_ButtonControlTypeId && nom == "Répartir",
                    "sortir" => role == UIA_ButtonControlTypeId && nom == "Détacher cet onglet",
                    "rappel" => {
                        role == UIA_ButtonControlTypeId && nom == "Rattacher toutes les fenêtres"
                    }
                    "retour" => role == UIA_ButtonControlTypeId && nom == "Rattacher",
                    "inventaire" => role == UIA_ButtonControlTypeId && nom == "Inventaire",
                    "fiche" => role == UIA_ButtonControlTypeId && nom == "Fiche du poste",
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
    fn bouton(&self, id: &str) {
        // Au premier affichage, le bouton est une commande. Une fois aria-expanded
        // renseigné, WebView2 peut l'exposer comme un menu replié à développer.
        // On attend exclusivement un motif accessible et on agit une seule fois.
        enum Geste {
            Developper(IUIAutomationExpandCollapsePattern),
            Invoquer(IUIAutomationInvokePattern),
            Basculer(IUIAutomationTogglePattern),
        }
        unsafe {
            let action = attendre(id, || {
                let b = self.controler(id)?;
                if id == "deskArrange" {
                    if let Ok(menu) = b.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(
                        UIA_ExpandCollapsePatternId,
                    ) {
                        if menu.CurrentExpandCollapseState().ok()? == ExpandCollapseState_Collapsed
                        {
                            return Some(Geste::Developper(menu));
                        }
                    }
                }
                if let Ok(c) =
                    b.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
                {
                    return Some(Geste::Invoquer(c));
                }
                b.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)
                    .ok()
                    .map(Geste::Basculer)
            });
            match action {
                Geste::Developper(menu) => {
                    println!("Développer · {id}");
                    if let Err(e) = menu.Expand() {
                        assert_eq!(e.code().0 as u32, UIA_E_ELEMENTNOTAVAILABLE);
                        // La vue précédente a été détruite. Seule l'ouverture
                        // du menu replié est idempotente, jamais ses commandes.
                        attendre("menu reconstruit", || {
                            let b = self.controler(id)?;
                            let m: IUIAutomationExpandCollapsePattern =
                                b.GetCurrentPatternAs(UIA_ExpandCollapsePatternId).ok()?;
                            match m.CurrentExpandCollapseState().ok()? {
                                ExpandCollapseState_Expanded => Some(()),
                                ExpandCollapseState_Collapsed => m.Expand().ok(),
                                _ => None,
                            }
                        });
                    }
                }
                Geste::Invoquer(c) => {
                    println!("Invoquer · {id}");
                    c.Invoke().unwrap();
                }
                Geste::Basculer(c) => {
                    println!("Basculer · {id}");
                    c.Toggle().unwrap();
                }
            }
        }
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
#[ignore = "Bureau Windows éphémère, compilation de travail"]
fn onglets() {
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
    // Seule la compilation de débogage isolée est fournie sans marqueur.
    if env::var("WX_ESSAIS").as_deref() == Ok("controller::relais::portable::bureau::onglets") {
        assert!(!dir.join("WAPTEXT.portable").exists());
        fs::write(dir.join("WAPTEXT.portable"), b"WAPTEXT-Portable-1\n").unwrap();
    }
    assert_eq!(
        fs::read(dir.join("WAPTEXT.portable")).unwrap(),
        b"WAPTEXT-Portable-1\n"
    );
    assert!(!dir.join("WAPTEXT-Master.json").exists());
    let maitre = json!({"format":"WAPTEXT-Master-2","appearance":{
        "format":"WAPTEXT-affichage","version":1,"display":{
            "theme":"light","pane":"none","enabled":["secondWindow"],"readOnly":true
        }
    }})
    .to_string();
    assert!(crate::master::checked(&maitre).is_some());
    fs::write(dir.join("WAPTEXT-Master.json"), maitre).unwrap();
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
    app.boite(&ui, w!("WAPTEXT · Navigation facultative"), true);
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
    assert_eq!(catalog["commands"].as_array().unwrap().len(), 7);
    println!("Accord et relevé fictif vérifiés, catalogue de sept commandes");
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
    let geste = |app: &mut App, id: u64, name: &str, args: Value, accord: Option<bool>| {
        let q = json!({"v":1,"id":id,"op":"call","revision":rev,"name":name,"args":args});
        writeln!(app.0.stdin.as_mut().unwrap(), "{q}").unwrap();
        if let Some(ok) = accord {
            app.boite(&ui, w!("WAPTEXT · Rapprochement local"), ok)
        }
        let msg = lire();
        assert_eq!(msg["op"], "result");
        assert_eq!(msg["id"], id);
        assert!(msg["ok"] == true);
        msg["value"].clone()
    };
    invoquer(&page.element("inventaire"));
    page.element("machineQuery");
    println!("Inventaire accessible sur le bureau");
    assert_eq!(
        geste(
            &mut app,
            4,
            "workspace.open",
            json!({"section":"Postes"}),
            None
        ),
        json!({"opened":true})
    );
    println!("workspace.open confirmé par la page");
    assert_eq!(
        geste(&mut app, 5, "workspace.focus", json!({}), None),
        json!({"focused":true})
    );
    println!("Premier plan Win32 confirmé");
    let postes = geste(
        &mut app,
        6,
        "inventory.by_user",
        json!({"user":r"PARC\essai"}),
        Some(true),
    );
    assert_eq!(postes["machines"].as_array().unwrap().len(), 2);
    assert_eq!(
        geste(
            &mut app,
            7,
            "inventory.open",
            json!({"id":postes["machines"][1]["id"]}),
            Some(true)
        ),
        json!({"opened":true})
    );
    println!("Deux candidats fictifs et ouverture de la seconde fiche confirmée");
    assert_eq!(
        geste(
            &mut app,
            8,
            "workspace.open",
            json!({"section":"Postes"}),
            None
        ),
        json!({"opened":true})
    );
    page.element("machineQuery");
    page.bouton("deskArrange");
    page.bouton("sortir");
    println!("Geste de détachement demandé sur la console");
    let h2 = app.fenetre(w!("WAPTEXT.Onglet"), w!("WAPTEXT · Inventaire"));
    let fen = unsafe {
        Page {
            racine: ui.ElementFromHandle(h2).unwrap(),
            tout: ui.CreateTrueCondition().unwrap(),
        }
    };
    fen.element("machineQuery");
    assert!(page.controler("machineQuery").is_none());
    fen.ecrire("machineQuery", "PC-ESSAI-1");
    println!("Fenêtre d’inventaire active et filtre modifié");
    let placer = |index: usize| unsafe {
        use windows::Win32::Foundation::{LPARAM, RECT, WPARAM};
        let mut pid = 0;
        GetWindowThreadProcessId(h2, Some(&mut pid));
        assert_eq!(pid, app.0.id());
        let _ = SendMessageW(
            h2,
            WM_SYSCOMMAND,
            Some(WPARAM(0x5800 + index * 16)),
            Some(LPARAM(0)),
        );
        let mut r = RECT::default();
        GetWindowRect(h2, &mut r).unwrap();
        assert!(r.right > r.left && r.bottom > r.top);
        r
    };
    let zones = (0..13).map(placer).collect::<Vec<_>>();
    assert_eq!(zones[0].right, zones[1].left);
    assert_eq!(zones[2].bottom, zones[3].top);
    assert_eq!(zones[4].right, zones[5].left);
    assert_eq!(zones[4].bottom, zones[6].top);
    assert_eq!(zones[8].right, zones[9].left);
    assert_eq!(zones[10].right, zones[11].left);
    assert!(zones[8].right > zones[0].right && zones[0].right > zones[10].right);
    println!("Treize placements Windows, limites des moitiés, des quarts et des tiers vérifiées");

    fen.bouton("retour");
    let filtre = page.element("machineQuery");
    unsafe {
        let saisie: IUIAutomationValuePattern =
            filtre.GetCurrentPatternAs(UIA_ValuePatternId).unwrap();
        assert_eq!(saisie.CurrentValue().unwrap().to_string(), "PC-ESSAI-1");
    }
    println!("Onglet rattaché, filtre conservé");
    attendre("fermeture du premier cadre", || unsafe {
        (!IsWindow(Some(h2)).as_bool()).then_some(())
    });
    page.bouton("deskArrange");
    page.bouton("sortir");
    let h3 = app.fenetre(w!("WAPTEXT.Onglet"), w!("WAPTEXT · Inventaire"));
    let fen = unsafe {
        Page {
            racine: ui.ElementFromHandle(h3).unwrap(),
            tout: ui.CreateTrueCondition().unwrap(),
        }
    };
    fen.element("machineQuery");
    unsafe {
        PostMessageW(
            Some(h3),
            WM_CLOSE,
            windows::Win32::Foundation::WPARAM(0),
            windows::Win32::Foundation::LPARAM(0),
        )
        .unwrap();
    }
    let filtre = page.element("machineQuery");
    unsafe {
        let saisie: IUIAutomationValuePattern =
            filtre.GetCurrentPatternAs(UIA_ValuePatternId).unwrap();
        assert_eq!(saisie.CurrentValue().unwrap().to_string(), "PC-ESSAI-1");
    }
    println!("Fermeture de la fenêtre détachée et retour du filtre confirmés");

    attendre("fermeture du deuxième cadre", || unsafe {
        (!IsWindow(Some(h3)).as_bool()).then_some(())
    });
    assert_eq!(
        geste(
            &mut app,
            9,
            "workspace.open",
            json!({"section":"Accueil"}),
            None
        ),
        json!({"opened":true})
    );
    page.bouton("deskArrange");
    page.bouton("sortir");
    let fiche = app.fenetre(w!("WAPTEXT.Onglet"), w!("WAPTEXT · Fiche du poste"));
    let secondaire = unsafe {
        Page {
            racine: ui.ElementFromHandle(fiche).unwrap(),
            tout: ui.CreateTrueCondition().unwrap(),
        }
    };
    secondaire.element("retour");
    page.bouton("inventaire");
    page.element("machineQuery");
    page.bouton("deskArrange");
    page.bouton("sortir");
    let inventaire = app.fenetre(w!("WAPTEXT.Onglet"), w!("WAPTEXT · Inventaire"));
    assert_ne!(fiche, inventaire);
    let flottant = unsafe {
        Page {
            racine: ui.ElementFromHandle(inventaire).unwrap(),
            tout: ui.CreateTrueCondition().unwrap(),
        }
    };
    flottant.element("machineQuery");
    println!("Deux fenêtres distinctes et interactives");
    unsafe {
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        let menu = GetSystemMenu(inventaire, false);
        let liste = GetSubMenu(menu, GetMenuItemCount(Some(menu)) - 1);
        assert_eq!(GetMenuItemID(liste, 0), 0x6000);
        let _ = SendMessageW(
            inventaire,
            WM_INITMENUPOPUP,
            Some(WPARAM(liste.0 as usize)),
            Some(LPARAM(0)),
        );
        let n = GetMenuItemCount(Some(liste));
        assert!(n > 0);
        assert!((0..n).any(|i| GetMenuState(liste, i as u32, MF_BYPOSITION) & MF_CHECKED.0 != 0));
        println!("Sélecteur d’écran du cadre, {n} entrée(s), écran courant coché");
    }
    for (rang, (id, cible)) in [
        ("fiche", fiche),
        ("inventaire", inventaire),
        ("inventaire", inventaire),
        ("fiche", fiche),
        ("inventaire", inventaire),
        ("fiche", fiche),
    ]
    .into_iter()
    .enumerate()
    {
        unsafe {
            assert!(IsWindow(Some(inventaire)).as_bool() && IsWindow(Some(fiche)).as_bool());
            if rang == 2 || rang == 3 {
                let _ = ShowWindow(cible, SW_MINIMIZE);
                assert!(IsIconic(cible).as_bool());
            }
            let _ = SetForegroundWindow(h);
            page.element(id).SetFocus().unwrap();
        }
        attendre("console au premier plan", || unsafe {
            (GetForegroundWindow() == h).then_some(())
        });
        page.bouton(id);
        attendre("cadre exact au premier plan", || unsafe {
            (GetForegroundWindow() == cible && !IsIconic(cible).as_bool()).then_some(())
        });
        thread::sleep(Duration::from_millis(250));
        assert_eq!(unsafe { GetForegroundWindow() }, cible);
        println!("Premier plan Windows vérifié sur {id}, étape {}", rang + 1);
    }
    page.bouton("inventaire");
    flottant.bouton("retour");
    attendre("retour de l’inventaire seul", || unsafe {
        (!IsWindow(Some(inventaire)).as_bool() && IsWindow(Some(fiche)).as_bool()).then_some(())
    });
    let recherche = page.element("machineQuery");
    let au_clavier = || unsafe {
        GetForegroundWindow() == h && recherche.CurrentHasKeyboardFocus().unwrap().as_bool()
    };
    unsafe {
        let _ = SetForegroundWindow(h);
        recherche.SetFocus().unwrap();
    }
    attendre("recherche au premier plan", || au_clavier().then_some(()));
    page.ecrire("machineQuery", "PC-ESSAI-2");
    unsafe {
        assert!(au_clavier() && IsWindow(Some(fiche)).as_bool());
        let mut pid = 0;
        GetWindowThreadProcessId(fiche, Some(&mut pid));
        assert_eq!(pid, app.0.id());
        PostMessageW(
            Some(fiche),
            WM_CLOSE,
            windows::Win32::Foundation::WPARAM(0),
            windows::Win32::Foundation::LPARAM(0),
        )
        .unwrap();
    }
    attendre("fermeture de la fiche en arrière-plan", || unsafe {
        (!IsWindow(Some(fiche)).as_bool()).then_some(())
    });
    // Couvrir aussi la remise en place asynchrone du contenu par WebView2.
    for _ in 0..10 {
        thread::sleep(Duration::from_millis(100));
        assert!(au_clavier());
    }
    unsafe {
        let saisie: IUIAutomationValuePattern =
            recherche.GetCurrentPatternAs(UIA_ValuePatternId).unwrap();
        assert_eq!(saisie.CurrentValue().unwrap().to_string(), "PC-ESSAI-2");
    }
    println!("Fiche fermée en arrière-plan, focus et saisie conservés dans le même filtre");

    // Actionner le titre immédiatement suivi de ses propres options. Ainsi le
    // raccourci de navigation "WADS" ne se confond pas avec le titre de la barre.
    let bureau = |id: &str| {
        unsafe {
            let _ = SetForegroundWindow(h);
        }
        attendre("console active avant le titre", || unsafe {
            (GetForegroundWindow() == h && page.controler(id)?.SetFocus().is_ok()).then_some(())
        });
        thread::sleep(Duration::from_millis(180));
    };
    let mut libres = Vec::new();
    let titres = [
        ("Inventaire", w!("WAPTEXT · Inventaire")),
        ("Fiche du poste", w!("WAPTEXT · Fiche du poste")),
        ("Dépôt privé", w!("WAPTEXT · Dépôt privé")),
        (
            "Logiciels et correctifs",
            w!("WAPTEXT · Logiciels et correctifs"),
        ),
        ("Requêtes WAPT", w!("WAPTEXT · Requêtes WAPT")),
        ("Explorateur AD", w!("WAPTEXT · Explorateur AD")),
        ("Suivi", w!("WAPTEXT · Suivi")),
        ("Lots", w!("WAPTEXT · Lots")),
        ("WADS", w!("WAPTEXT · wads")),
    ];
    for (nom, titre) in titres {
        let id = format!("onglet-{nom}");
        bureau(&id);
        page.bouton(&id);
        thread::sleep(Duration::from_millis(350));
        bureau("deskArrange");
        page.bouton("deskArrange");
        page.bouton("sortir");
        let handle = app.fenetre(w!("WAPTEXT.Onglet"), titre);
        attendre("nouveau cadre visible", || unsafe {
            IsWindowVisible(handle).as_bool().then_some(())
        });
        assert!(libres
            .iter()
            .all(|(_, w)| *w != handle && unsafe { IsWindow(Some(*w)).as_bool() }));
        libres.push((id, handle));
        println!("Cadres simultanés vérifiés · {}", libres.len());
    }
    for (id, handle) in libres.iter().rev() {
        bureau(id);
        page.bouton(id);
        attendre("premier plan des neuf cadres", || unsafe {
            (GetForegroundWindow() == *handle).then_some(())
        });
        thread::sleep(Duration::from_millis(250));
        assert_eq!(unsafe { GetForegroundWindow() }, *handle);
        println!("Rappel individuel vérifié · {id}");
    }
    bureau("deskArrange");
    page.bouton("deskArrange");
    page.bouton("rappel");
    attendre("retour des neuf cadres", || {
        libres
            .iter()
            .all(|(_, w)| unsafe { !IsWindow(Some(*w)).as_bool() })
            .then_some(())
    });
    let saisie: IUIAutomationValuePattern = unsafe {
        page.element("machineQuery")
            .GetCurrentPatternAs(UIA_ValuePatternId)
            .unwrap()
    };
    assert_eq!(
        unsafe { saisie.CurrentValue().unwrap().to_string() },
        "PC-ESSAI-2"
    );
    println!("Rappel collectif des neuf fenêtres et filtre vérifiés");
    fs::rename(&ini, profil.join("profil-retire.ini")).unwrap();
    let q = json!({"v":1,"op":"call","id":10,"name":"inventory.count","revision":rev,"args":{}});
    writeln!(app.0.stdin.as_mut().unwrap(), "{q}").unwrap();
    assert_eq!(lire(), json!({"v":1,"op":"revoke"}));
    println!("Profil retiré, révocation vérifiée");
    drop(app);
    let appels = srv.requests();
    assert!(appels[0].starts_with("POST /api/v3/login "));
    assert!(appels[1].starts_with("GET /api/v1/hosts?"));
    drop(appels);
    fs::rename(profil.join("profil-retire.ini"), &ini).unwrap();
    // Nouvelle console ordinaire, sans Relais. Aucun compte n'est fourni à la reprise.
    use windows::Win32::Foundation::{LPARAM, RECT, WPARAM};
    let demarrer = || {
        let a = App(Command::new(dir.join("WAPTEXT.exe"))
            .current_dir(&dir)
            .env("LOCALAPPDATA", &session)
            .env(
                "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
                "--force-renderer-accessibility",
            )
            .env("WEBVIEW2_USER_DATA_FOLDER", dir.join("webview-test"))
            .spawn()
            .unwrap());
        let h = a.fenetre(w!("DEMO00.WAPTEXT.WebView2"), PCWSTR::null());
        let page = unsafe {
            Page {
                racine: ui.ElementFromHandle(h).unwrap(),
                tout: ui.CreateTrueCondition().unwrap(),
            }
        };
        page.element("deskArrange");
        thread::sleep(Duration::from_secs(2));
        (a, h, page)
    };
    let arreter = |mut a: App, h| unsafe {
        PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap();
        assert!(attendre("fermeture normale", || a.0.try_wait().unwrap()).success());
        thread::sleep(Duration::from_millis(650));
    };
    let rectangle = |h| unsafe {
        let mut r = RECT::default();
        GetWindowRect(h, &mut r).unwrap();
        r
    };
    let placer = |h, i| unsafe {
        let _ = SendMessageW(
            h,
            WM_SYSCOMMAND,
            Some(WPARAM(0x5800usize + i * 16usize)),
            Some(LPARAM(0)),
        );
        rectangle(h)
    };
    let (a, h, page) = demarrer();
    let principal = placer(h, 0usize);
    let mut avant = Vec::new();
    for (i, (nom, titre)) in titres.iter().enumerate() {
        let id = format!("onglet-{nom}");
        unsafe {
            let _ = SetForegroundWindow(h);
        }
        unsafe {
            page.element(&id).SetFocus().unwrap();
        }
        page.bouton(&id);
        thread::sleep(Duration::from_millis(450));
        unsafe {
            page.element("deskArrange").SetFocus().unwrap();
        }
        page.bouton("deskArrange");
        page.bouton("sortir");
        let o = a.fenetre(w!("WAPTEXT.Onglet"), *titre);
        attendre("visible avant fermeture", || unsafe {
            IsWindowVisible(o).as_bool().then_some(())
        });
        avant.push(placer(o, i + 1));
        if i == 8 {
            unsafe {
                let _ = ShowWindow(o, SW_MAXIMIZE);
            }
        }
        if i == 7 {
            unsafe {
                let _ = ShowWindow(o, SW_MINIMIZE);
            }
        }
    }
    thread::sleep(Duration::from_secs(1));
    arreter(a, h);
    println!("Fermeture de la console avec neuf fenêtres vérifiée");
    let (a, h, page) = demarrer();
    println!(
        "Bureau après lancement {:?} attendu {:?}",
        rectangle(h),
        principal
    );
    assert_eq!(rectangle(h), principal);
    for (i, (nom, titre)) in titres.iter().enumerate() {
        let o = a.fenetre(w!("WAPTEXT.Onglet"), *titre);
        attendre("fenêtre restaurée", || unsafe {
            (IsWindowVisible(o).as_bool() && !IsIconic(o).as_bool()).then_some(())
        });
        println!("Reprise {nom} {:?} attendu {:?}", rectangle(o), avant[i]);
        if i == 8 {
            unsafe {
                assert!(IsZoomed(o).as_bool());
                let _ = ShowWindow(o, SW_RESTORE);
            }
        }
        assert_eq!(rectangle(o), avant[i]);
        println!("Reprise sur le même écran vérifiée · {nom}");
    }
    unsafe {
        let _ = SetForegroundWindow(h);
    }
    page.bouton("deskArrange");
    page.bouton("rappel");
    attendre("toutes les fenêtres rattachées", || unsafe {
        FindWindowW(w!("WAPTEXT.Onglet"), PCWSTR::null())
            .is_err()
            .then_some(())
    });
    arreter(a, h);
    let (a, h, _) = demarrer();
    assert!(unsafe { FindWindowW(w!("WAPTEXT.Onglet"), PCWSTR::null()).is_err() });
    arreter(a, h);
    println!("Rattachement conservé au lancement suivant vérifié");
}
