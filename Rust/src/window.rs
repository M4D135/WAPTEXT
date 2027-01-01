//! Fenêtre Windows et échanges JSON avec WebView2.
//! Tout appel COM reste sur le thread STA. Seules des chaînes transitent vers le contrôleur.
use std::{
    cell::{Cell, RefCell},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender, SyncSender, TryRecvError},
    time::{Duration, Instant},
};

use webview2_com::{
    take_pwstr, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, DownloadStartingEventHandler,
    LaunchingExternalUriSchemeEventHandler, Microsoft::Web::WebView2::Win32::*,
    NavigationStartingEventHandler, NewWindowRequestedEventHandler,
    PermissionRequestedEventHandler, ProcessFailedEventHandler, WebMessageReceivedEventHandler,
};
use windows::{
    core::{w, Error, Interface, Result as WinResult, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::{E_POINTER, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM},
        System::{
            Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED},
            LibraryLoader::GetModuleHandleW,
        },
        UI::{
            HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2},
            WindowsAndMessaging::*,
        },
    },
};

mod seconde;
mod placement;
mod pilotage;
mod onglets;
mod reprise;

const CLASS: PCWSTR = w!("DEMO00.WAPTEXT.WebView2");
const HOST: PCWSTR = w!("waptext.invalid");
const PAGE: &str = "https://waptext.invalid/index.html";
const TIMER: usize = 1;
const TIMEOUT: Duration = Duration::from_secs(40);

// Une fenêtre par thread STA. La procédure Win32 ne possède aucun pointeur vers
// le gestionnaire métier. Les événements COM lui transmettent des données bornées.
thread_local! {
    static VIEW: RefCell<Option<ICoreWebView2Controller>> = const { RefCell::new(None) };
    static CLOSE: Cell<bool> = const { Cell::new(false) };
    static FAILED: Cell<bool> = const { Cell::new(false) };
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

struct Frame {
    handle: HWND,
    instance: HINSTANCE,
}

static OWNER: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
pub(crate) fn owner() -> HWND {
    HWND(OWNER.load(std::sync::atomic::Ordering::Acquire) as _)
}

impl Drop for Frame {
    fn drop(&mut self) {
        unsafe {
            OWNER.store(0, std::sync::atomic::Ordering::Release);
            let _ = KillTimer(Some(self.handle), TIMER);
            if let Some(controller) = VIEW.take() {
                let _ = controller.Close();
            }
            let _ = DestroyWindow(self.handle);
            let _ = UnregisterClassW(CLASS, Some(self.instance));
        }
    }
}

fn frame() -> WinResult<Frame> {
    unsafe {
        // Si un manifeste fixe déjà le mode DPI, Windows conserve cette décision.
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mut area = RECT::default();
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(std::ptr::addr_of_mut!(area).cast()),
            Default::default(),
        )?;
        let width = (area.right - area.left).min(1340);
        let height = (area.bottom - area.top).min(910);
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        let class = WNDCLASSW {
            hInstance: instance,
            lpszClassName: CLASS,
            lpfnWndProc: Some(window_proc),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            // MAKEINTRESOURCEW(1) désigne l’icône embarquée dans l’exécutable.
            hIcon: LoadIconW(Some(instance), PCWSTR(1 as *const u16))
                .or_else(|_| LoadIconW(None, IDI_APPLICATION))?,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(Error::from_win32());
        }
        let window = CreateWindowExW(
            Default::default(),
            CLASS,
            w!("WAPTEXT  ·  Parc WAPT & AD"),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            area.left + (area.right - area.left - width) / 2,
            area.top + (area.bottom - area.top - height) / 2,
            width,
            height,
            None,
            None,
            Some(instance),
            None,
        );
        let handle = window.inspect_err(|_| {
            let _ = UnregisterClassW(CLASS, Some(instance));
        })?;
        let frame = Frame { handle, instance };
        if SetTimer(Some(handle), TIMER, 50, None) == 0 {
            return Err(Error::from_win32());
        }
        Ok(frame)
    }
}

fn fit(hwnd: HWND, controller: &ICoreWebView2Controller) -> WinResult<()> {
    unsafe {
        if IsIconic(hwnd).as_bool() {
            return controller.SetIsVisible(false);
        }
        let mut rect = RECT::default();
        GetClientRect(hwnd, &mut rect)?;
        controller.SetBounds(rect)?;
        controller.SetIsVisible(true)
    }
}

extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_INITMENUPOPUP => placement::preparer(hwnd, wp),
            WM_SYSCOMMAND if placement::commande(hwnd, wp) => return LRESULT(0),
            WM_CLOSE => {
                // Seule la réponse du contrôleur peut valider une fermeture.
                CLOSE.set(true);
                return LRESULT(0);
            }
            WM_SIZE | WM_MOVE | WM_SETFOCUS => {
                // Libérer l’emprunt avant tout appel COM susceptible de rappeler Win32.
                let current = VIEW.with_borrow(Clone::clone);
                if let Some(view) = current {
                    let _ = match msg {
                        WM_SIZE => fit(hwnd, &view),
                        WM_MOVE => view.NotifyParentWindowPositionChanged(),
                        _ => view.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC),
                    };
                }
            }
            WM_GETMINMAXINFO if lp.0 != 0 => {
                // Windows fournit un MINMAXINFO modifiable pendant le traitement de ce message.
                let info = &mut *(lp.0 as *mut MINMAXINFO);
                info.ptMinTrackSize.x = 780.min(info.ptMaxTrackSize.x);
                info.ptMinTrackSize.y = 510.min(info.ptMaxTrackSize.y);
                return LRESULT(0);
            }
            WM_DPICHANGED if lp.0 != 0 => {
                let r = *(lp.0 as *const RECT);
                let _ = SetWindowPos(
                    hwnd,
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
        DefWindowProcW(hwnd, msg, wp, lp)
    }
}

type Started = WinResult<ICoreWebView2Controller>;

fn controller(
    hwnd: HWND,
    env: ICoreWebView2Environment,
    ready: SyncSender<Started>,
) -> WinResult<()> {
    unsafe {
        let env: ICoreWebView2Environment10 = env.cast()?;
        let options = env.CreateCoreWebView2ControllerOptions()?;
        options.SetIsInPrivateModeEnabled(true)?;
        let done =
            CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |hr, view| {
                let result = hr.and_then(|_| view.ok_or_else(|| Error::from(E_POINTER)));
                let _ = ready.try_send(result);
                Ok(())
            }));
        env.CreateCoreWebView2ControllerWithOptions(hwnd, &options, &done)
    }
}

fn start(hwnd: HWND, profile: &Path) -> WinResult<Receiver<Started>> {
    let (tx, rx) = mpsc::sync_channel(1);
    let callback =
        CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |hr, env| {
            let init = hr
                .and_then(|_| env.ok_or_else(|| Error::from(E_POINTER)))
                .and_then(|env| controller(hwnd, env, tx.clone()));
            if let Err(e) = init {
                let _ = tx.try_send(Err(e));
            }
            Ok(())
        }));
    unsafe {
        CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            &HSTRING::from(profile),
            None,
            &callback,
        )?;
    }
    Ok(rx)
}

fn read_string(get: impl FnOnce(*mut PWSTR) -> WinResult<()>) -> WinResult<String> {
    let mut value = PWSTR::null();
    get(&mut value)?;
    Ok(take_pwstr(value))
}

fn trusted(view: &ICoreWebView2) -> bool {
    read_string(|p| unsafe { view.Source(p) }).is_ok_and(|origin| origin == PAGE)
}

fn securiser(
    controller: &ICoreWebView2Controller,
    principal: bool,
    depot: bool,
) -> WinResult<ICoreWebView2> {
    unsafe {
        controller
            .cast::<ICoreWebView2Controller4>()?
            // Un fichier de lieux peut être déposé. Toute navigation reste refusée plus bas.
            .SetAllowExternalDrop(depot)?;
        let view = controller.CoreWebView2()?;
        let settings: ICoreWebView2Settings4 = view.Settings()?.cast()?;
        settings.SetAreDevToolsEnabled(false)?;
        settings.SetAreBrowserAcceleratorKeysEnabled(false)?;
        settings.SetAreHostObjectsAllowed(false)?;
        settings.SetAreDefaultContextMenusEnabled(false)?;
        settings.SetAreDefaultScriptDialogsEnabled(false)?;
        settings.SetIsPasswordAutosaveEnabled(false)?;
        settings.SetIsGeneralAutofillEnabled(false)?;
        settings.SetIsStatusBarEnabled(false)?;
        settings.SetIsBuiltInErrorPageEnabled(false)?;
        settings.SetIsWebMessageEnabled(principal)?;

        let extended: ICoreWebView2_4 = view.cast()?;
        let mut token = 0;
        view.add_FrameNavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(|_, args| {
                if let Some(e) = args {
                    e.SetCancel(true)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
        view.add_PermissionRequested(
            &PermissionRequestedEventHandler::create(Box::new(|_, args| {
                if let Some(e) = args {
                    e.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
        extended.add_DownloadStarting(
            &DownloadStartingEventHandler::create(Box::new(|_, args| {
                if let Some(e) = args {
                    e.SetCancel(true)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
        if let Ok(v18) = view.cast::<ICoreWebView2_18>() {
            v18.add_LaunchingExternalUriScheme(
                &LaunchingExternalUriSchemeEventHandler::create(Box::new(|_, args| {
                    if let Some(e) = args {
                        e.SetCancel(true)?;
                    }
                    Ok(())
                })),
                &mut token,
            )?;
        }
        Ok(view)
    }
}

fn configure(
    web: &Path,
    mode: Mode,
    controller: &ICoreWebView2Controller,
    incoming: Sender<String>,
    lien: Option<crate::controller::seconde::Lien>,
) -> WinResult<ICoreWebView2> {
    unsafe {
        let view = securiser(controller, true, mode != Mode::Demonstration)?;
        let extended: ICoreWebView2_4 = view.cast()?;
        extended.SetVirtualHostNameToFolderMapping(
            HOST,
            &HSTRING::from(web),
            COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_DENY,
        )?;
        // Tous les abonnements sont liés au contrôleur et libérés par Close().
        // Aucun callback ne capture de référence forte à la vue.
        let mut token = 0;
        let mut first = true;
        view.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                if let Some(e) = args {
                    let valid = first && read_string(|p| e.Uri(p)).is_ok_and(|url| url == PAGE);
                    if valid {
                        first = false;
                    } else {
                        e.SetCancel(true)?;
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
        onglets::ecouter(&view, lien.clone())?;
        view.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(|_, args| {
                if let Some(e) = args {
                    let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                    e.ProcessFailedKind(&mut kind)?;
                    if matches!(
                        kind,
                        COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED
                            | COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
                    ) {
                        FAILED.set(true);
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
        view.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |sender, args| {
                if let (Some(source), Some(event)) = (sender, args) {
                    if trusted(&source) && read_string(|p| event.Source(p))? == PAGE {
                        let json = read_string(|p| event.WebMessageAsJson(p))?;
                        // Un message texte ne peut pas imiter le signal de fermeture natif.
                        if json.trim_start().starts_with('{') {
                            let _ = incoming.send(json);
                        } else if let Some(nom) = json.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
                            if let Some(l) = lien.as_ref().filter(|_| nom.starts_with("Disposition:")) {
                                reprise::message(&source, l, &json);
                            } else {
                                onglets::activer(lien.as_ref(), nom);
                            }
                        }
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
        // Fixée avant la première page, comme le thème : rien ne saute à l’écran.
        if mode != Mode::Demonstration {
            let _ = controller.SetZoomFactor(crate::zoom::opening(&crate::prefs::appearance()));
        }
        view.Navigate(&HSTRING::from(PAGE))?;
        Ok(view)
    }
}

/// Un refus de WebView2 garde la taille en cours. La console continue.
fn enlarge(factor: Option<f64>) {
    // Libérer l’emprunt avant tout appel COM susceptible de rappeler Win32.
    let current = VIEW.with_borrow(Clone::clone);
    if let (Some(view), Some(factor)) = (current, factor) {
        let _ = unsafe { view.SetZoomFactor(factor) };
    }
}

fn runtime_error(error: Error) -> String {
    format!("Microsoft Edge WebView2 indisponible ou incompatible (0x{:08X}). Vérifiez le runtime Evergreen et le profil Windows.", error.code().0)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Console,
    Verification,
    Demonstration,
}

pub(crate) fn run(
    root: &Path,
    mode: Mode,
    partage: Option<&crate::controller::seconde::Lien>,
    navigation: Option<Receiver<crate::controller::relais::navigation::Requete>>,
    mut handler: impl FnMut(String) + 'static,
    replies: Receiver<String>,
) -> Result<(), String> {
    let verif = mode == Mode::Verification;
    let web = root.join("Web");
    if !web.join("index.html").is_file() {
        return Err("Page WAPTEXT introuvable. Réinstallez le pack.".into());
    }
    let profile =
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("Profil local Windows introuvable.")?)
            .join("DEMO00-WaptExternalTools")
            .join("WebView2");
    std::fs::create_dir_all(&profile).map_err(|_| "Dossier de profil WebView2 inaccessible.")?;
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(runtime_error)?;
    }
    let _apartment = Apartment;
    CLOSE.set(false);
    FAILED.set(false);
    let frame = frame().map_err(runtime_error)?;
    let hwnd = frame.handle;
    OWNER.store(hwnd.0 as isize, std::sync::atomic::Ordering::Release);
    let affichage = if mode == Mode::Console { reprise::initialiser(hwnd) } else { SW_SHOWNORMAL };
    let started = Instant::now();
    let ready = start(hwnd, &profile).map_err(runtime_error)?;
    // Aucune demande n’est perdue : le reste attend le passage suivant.
    let (incoming, requests) = mpsc::channel();
    let mut core = None;
    let mut initialized = false;
    let mut closing = false;
    let mut msg = MSG::default();
    let mut taskbar = crate::taskbar::Taskbar::default();
    // Détruite avant le cadre principal sur toute sortie, erreur comprise.
    let mut secondaire = seconde::Fenetre::default();
    let _onglets = onglets::Bureau;

    // La même boucle pompe Win32 pendant le démarrage asynchrone et après Init.
    // Les appels au contrôleur restent en dehors des callbacks COM.
    loop {
        match unsafe { GetMessageW(&mut msg, None, 0, 0).0 } {
            -1 => return Err("Erreur dans la boucle de messages Windows.".into()),
            0 => return Err("Fenêtre WAPTEXT interrompue.".into()),
            _ => {}
        }
        if msg.hwnd != hwnd || msg.message != WM_TIMER || msg.wParam.0 != TIMER {
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            continue;
        }
        if FAILED.get() {
            return Err("WebView2 a quitté de manière inattendue. Relancez WAPTEXT.".into());
        }
        if !closing && !initialized && started.elapsed() > TIMEOUT {
            return Err("WebView2 ou la page locale ne répond pas après 40 secondes.".into());
        }
        if core.is_none() {
            match ready.try_recv() {
                Ok(result) => {
                    let ctrl = result.map_err(runtime_error)?;
                    VIEW.set(Some(ctrl.clone()));
                    fit(hwnd, &ctrl).map_err(runtime_error)?;
                    core = Some(configure(&web, mode, &ctrl, incoming.clone(), partage.filter(|_| mode == Mode::Console).cloned()).map_err(runtime_error)?);
                    if !verif {
                        unsafe {
                            let _ = ShowWindow(hwnd, affichage);
                        }
                    }
                }
                Err(TryRecvError::Disconnected) => {
                    return Err("Démarrage WebView2 interrompu.".into())
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if !verif && !closing && CLOSE.replace(false) {
            if let Some(lien) = partage.filter(|_| initialized && mode == Mode::Console) {
                let _ = reprise::enregistrer(hwnd, lien, false);
            }
            closing = true;
            secondaire.fermer();
            handler(crate::END.to_owned());
        }
        for mut request in requests.try_iter().take(24) {
            // Le contrôleur termine les travaux en cours et envoie son accusé de fermeture.
            if closing {
                continue;
            }
            if !initialized {
                let init = serde_json::from_str::<serde_json::Value>(&request)
                    .is_ok_and(|v| v["action"] == "Init");
                if !init {
                    continue;
                }
                if verif {
                    return Ok(());
                }
                initialized = true;
            }
            // L’icône et la taille du texte appartiennent à la fenêtre. Le contrôleur
            // ne voit pas ces messages.
            if partage.is_some_and(|lien| lien.observer(&mut request)) {
                continue;
            }
            if mode == Mode::Demonstration {
                handler(request);
            } else if let Some(factor) = crate::zoom::read(&request) {
                enlarge(factor);
            } else if !taskbar.receive(&request) {
                handler(request);
            }
        }
        if verif {
            continue;
        }
        if mode == Mode::Console {
            onglets::suivre(partage.filter(|_| !closing), core.as_ref());
            taskbar.tick(hwnd);
            if initialized && !closing {
                if let (Some(rx),Some(view))=(&navigation,core.as_ref().filter(|v|trusted(v))) {
                    if let Ok(demande)=rx.try_recv() {pilotage::afficher(hwnd,view,demande);}
                }
            }
            if let Some(lien) = partage.filter(|_| !closing) {
                let echec = secondaire.suivre(hwnd, lien).is_err();
                placement::actualiser(hwnd, secondaire.cadre(), !echec && lien.placement());
                if echec {
                    secondaire.fermer();
                    lien.fermer();
                    if let Some(view) = core.as_ref().filter(|v| trusted(v)) {
                        unsafe {
                            let _ = view.PostWebMessageAsJson(w!(r#"{"action":"ErreurSeconde"}"#));
                        }
                    }
                }
            }
        }
        for _ in 0..32 {
            let reply = match replies.try_recv() {
                Ok(line) if line == crate::END => return Ok(()),
                Ok(line) => line,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    return Err("Contrôleur WAPTEXT déconnecté.".into())
                }
            };
            let view = core
                .as_ref()
                .filter(|v| trusted(v))
                .ok_or("La page WAPTEXT n’est plus disponible. Transmission interrompue.")?;
            unsafe {
                view.PostWebMessageAsJson(&HSTRING::from(reply))
                    .map_err(runtime_error)?;
            }
        }
    }
}
