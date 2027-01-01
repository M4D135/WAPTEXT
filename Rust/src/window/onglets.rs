//! Un document vide de même origine reçoit la section de la page principale.
//! Seule la page initiale conserve le pont, la session et ses confirmations.
use super::*;
use crate::controller::seconde::Lien;
use std::rc::Rc;
use webview2_com::{ExecuteScriptCompletedHandler, WindowCloseRequestedEventHandler};

const CLASSE: PCWSTR = w!("WAPTEXT.Onglet");
struct Ouverture {
    demande: ICoreWebView2NewWindowRequestedEventArgs,
    delai: ICoreWebView2Deferral,
    debut: Instant,
    attente: Receiver<Started>,
}
impl Drop for Ouverture {
    fn drop(&mut self) {
        unsafe {
            let _ = self.delai.Complete();
        }
    }
}

struct Cadre {
    h: HWND,
    nom: String,
    generation: u64,
    debut: Option<Ouverture>,
    vue: Option<ICoreWebView2Controller>,
    fermer: Rc<Cell<bool>>,
    position: Option<crate::ecrans::Position>,
}

thread_local! {
    static CADRES: RefCell<Vec<Cadre>> = const { RefCell::new(Vec::new()) };
    static MODULE: Cell<Option<HINSTANCE>> = const { Cell::new(None) };
}

/// Uniquement le nom interne envoyé par le bureau de confiance. Jamais de
/// poignée fournie par la page, ni d'activation à partir d'un autre programme.
pub(super) fn activer(lien: Option<&Lien>, nom: &str) {
    let Some(generation) = lien.and_then(|l| l.onglet(nom)) else {
        return;
    };
    let cible = CADRES.with_borrow(|liste| {
        liste
            .iter()
            .find(|o| {
                o.nom == nom && o.generation == generation && o.vue.is_some() && !o.fermer.get()
            })
            .map(|o| o.h)
    });
    let Some(h) = cible else { return };
    unsafe {
        // Tous nos cadres appartiennent au même thread STA. Si l'utilisateur
        // a déjà changé d'application, signaler la fenêtre sans l'interrompre.
        let avant = GetForegroundWindow();
        if !avant.0.is_null()
            && GetWindowThreadProcessId(avant, None) == GetWindowThreadProcessId(h, None)
        {
            if IsIconic(h).as_bool() {
                let _ = ShowWindow(h, SW_RESTORE);
            }
            let _ = SetForegroundWindow(h);
        }
        if GetForegroundWindow() != h {
            let _ = FlashWindow(h, true);
        }
    }
}

pub(super) struct Bureau;
impl Drop for Bureau {
    fn drop(&mut self) {
        drop(CADRES.take());
        if let Some(module) = MODULE.take() {
            unsafe {
                let _ = UnregisterClassW(CLASSE, Some(module));
            }
        }
    }
}
impl Drop for Cadre {
    fn drop(&mut self) {
        drop(self.debut.take());
        unsafe {
            if let Some(v) = self.vue.take() {
                let _ = v.Close();
            }
            let _ = DestroyWindow(self.h);
        }
    }
}

extern "system" fn procedure(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_INITMENUPOPUP => placement::preparer(h, wp),
            WM_SYSCOMMAND if placement::placer(h, wp) => return LRESULT(0),
            WM_CLOSE => {
                CADRES.with_borrow(|liste| {
                    if let Some(o) = liste.iter().find(|o| o.h == h) {
                        o.fermer.set(true);
                    }
                });
                return LRESULT(0);
            }
            WM_SIZE | WM_MOVE | WM_SETFOCUS => {
                let v = CADRES.with_borrow(|liste| {
                    liste.iter().find(|o| o.h == h).and_then(|o| o.vue.clone())
                });
                if let Some(v) = v {
                    let _ = match msg {
                        WM_SIZE => fit(h, &v),
                        WM_MOVE => v.NotifyParentWindowPositionChanged(),
                        _ => v.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC),
                    };
                }
            }
            WM_DPICHANGED if lp.0 != 0 => {
                let r = *(lp.0 as *const RECT);
                let _ = SetWindowPos(
                    h,
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(h, msg, wp, lp)
    }
}

fn creer(nom: &str) -> WinResult<HWND> {
    unsafe {
        let module = HINSTANCE(GetModuleHandleW(None)?.0);
        if MODULE.get().is_none() {
            let classe = WNDCLASSW {
                hInstance: module,
                lpszClassName: CLASSE,
                lpfnWndProc: Some(procedure),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                hIcon: LoadIconW(Some(module), PCWSTR(1 as *const u16))
                    .or_else(|_| LoadIconW(None, IDI_APPLICATION))?,
                ..Default::default()
            };
            if RegisterClassW(&classe) == 0 {
                return Err(Error::from_win32());
            }
            MODULE.set(Some(module));
        }
        let titre = match nom.trim_start_matches("WAPTEXT_") {
            "Postes" => "Inventaire",
            "Accueil" => "Fiche du poste",
            "Applications" => "Logiciels et correctifs",
            "Inventaire" => "Matériel du poste",
            "Requetes" => "Requêtes WAPT",
            "Annuaire" => "Explorateur AD",
            "Operations" => "Suivi",
            "Depot" => "Dépôt privé",
            id => id,
        };
        let mut pt = windows::Win32::Foundation::POINT::default();
        GetCursorPos(&mut pt)?;
        let h = CreateWindowExW(
            Default::default(),
            CLASSE,
            &HSTRING::from(format!("WAPTEXT · {titre}")),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            pt.x.saturating_sub(100),
            pt.y.saturating_sub(20),
            960,
            680,
            None,
            None,
            Some(module),
            None,
        )?;
        let _ = placement::ajouter(h);
        placement::centrer(h);
        Ok(h)
    }
}

// Appelant, geste utilisateur, URL, nom exact, état et unicité sont contrôlés
// avant la création. Une URL distante n’est jamais transmise à un autre hôte.
pub(super) fn ecouter(view: &ICoreWebView2, lien: Option<Lien>) -> WinResult<()> {
    unsafe {
        let mut token = 0;
        view.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(move |source, args| {
                let Some(demande) = args else { return Ok(()) };
                demande.SetHandled(true)?;
                let (Some(lien), Some(parent)) = (&lien, source.filter(trusted)) else {
                    return Ok(());
                };
                let mut geste = Default::default();
                demande.IsUserInitiated(&mut geste)?;
                if read_string(|p| demande.Uri(p))? != "about:blank" {
                    return Ok(());
                }
                let details: ICoreWebView2NewWindowRequestedEventArgs2 = demande.cast()?;
                let nom = read_string(|p| details.Name(p))?;
                let Some(generation) = lien.onglet(&nom) else {
                    return Ok(());
                };
                if CADRES.with_borrow(|liste| liste.iter().any(|o| o.nom == nom)) {
                    return Ok(());
                }
                // Hors geste, seule la reprise nominative de ce lancement est permise.
                let position = reprise::prendre(&nom, generation);
                if !geste.as_bool() && position.is_none() {
                    return Ok(());
                }
                let env = parent.cast::<ICoreWebView2_2>()?.Environment()?;
                let h = creer(&nom)?;
                let mut cadre = Cadre {
                    h,
                    nom,
                    generation,
                    debut: None,
                    vue: None,
                    fermer: Rc::default(),
                    position,
                };
                let (tx, attente) = mpsc::sync_channel(1);
                cadre.debut = Some(Ouverture {
                    delai: demande.GetDeferral()?,
                    demande,
                    debut: Instant::now(),
                    attente,
                });
                controller(h, env, tx)?;
                CADRES.with_borrow_mut(|liste| liste.push(cadre));
                Ok(())
            })),
            &mut token,
        )
    }
}

impl Cadre {
    fn ouvrir(&mut self) -> WinResult<bool> {
        let Some(debut) = self.debut.as_ref() else {
            return Ok(true);
        };
        let ctrl = match debut.attente.try_recv() {
            Ok(r) => r?,
            Err(TryRecvError::Disconnected) => return Ok(false),
            Err(TryRecvError::Empty) => return Ok(debut.debut.elapsed() < TIMEOUT),
        };
        self.vue = Some(ctrl.clone());
        let view = securiser(&ctrl, false, false)?;
        let fermer = self.fermer.clone();
        let mut token = 0;
        unsafe {
            let mut initial = true;
            view.add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                    if let Some(e) = args {
                        if !initial || read_string(|p| e.Uri(p)).as_deref() != Ok("about:blank") {
                            e.SetCancel(true)?;
                        }
                        initial = false;
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            ecouter(&view, None)?;
            view.add_WindowCloseRequested(
                &WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
                    fermer.set(true);
                    Ok(())
                })),
                &mut token,
            )?;
            let echec = self.fermer.clone();
            view.add_ProcessFailed(
                &ProcessFailedEventHandler::create(Box::new(move |_, _| {
                    echec.set(true);
                    Ok(())
                })),
                &mut token,
            )?;
            if let Some(parent) = VIEW.with_borrow(Clone::clone) {
                let mut zoom = 1.0;
                parent.ZoomFactor(&mut zoom)?;
                ctrl.SetZoomFactor(zoom)?;
            }
            fit(self.h, &ctrl)?;
            debut.demande.SetNewWindow(&view)?;
            drop(self.debut.take());
            let affichage = if let Some(p) = self.position.take() {
                let _ = placement::reprendre(self.h, &p, false);
                if p.agrandi {
                    SW_SHOWMAXIMIZED
                } else {
                    SW_SHOWNOACTIVATE
                }
            } else {
                SW_SHOWNORMAL
            };
            let _ = ShowWindow(self.h, affichage);
        }
        Ok(true)
    }
}

pub(super) fn positions(
    lien: &Lien,
) -> Option<std::collections::BTreeMap<String, crate::ecrans::Position>> {
    let liste = CADRES.with_borrow(|liste| {
        liste
            .iter()
            .filter(|o| !o.fermer.get())
            .map(|o| (o.nom.clone(), o.generation, o.h, o.vue.is_some()))
            .collect::<Vec<_>>()
    });
    liste
        .into_iter()
        .map(|(nom, g, h, prete)| {
            if !prete || lien.onglet(&nom) != Some(g) {
                return None;
            }
            Some((
                nom.strip_prefix("WAPTEXT_")?.to_owned(),
                placement::position(h)?,
            ))
        })
        .collect()
}

pub(super) fn suivre(lien: Option<&Lien>, principale: Option<&ICoreWebView2>) {
    if CADRES.with_borrow(Vec::is_empty) {
        return;
    }
    // Ne jamais emprunter la table pendant un rappel COM ou une destruction.
    for mut o in CADRES.take() {
        let active = lien.and_then(|l| l.onglet(&o.nom)) == Some(o.generation);
        if active && !o.fermer.get() && o.ouvrir().unwrap_or(false) {
            CADRES.with_borrow_mut(|liste| liste.push(o));
        } else if let Some(v) = principale.filter(|v| trusted(v)) {
            // Le nom est limité à la liste statique de contrôles, sans valeur métier.
            let script = format!("window.wxRattacher?.('{}')", o.nom);
            unsafe {
                let _ = v.ExecuteScript(
                    &HSTRING::from(script),
                    &ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(()))),
                );
            }
        }
    }
}
