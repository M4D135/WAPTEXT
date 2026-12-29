//! Fenêtre Windows et échanges JSON avec WebView2.
//! Les objets WebView2 et les dialogues restent sur le thread STA.
use std::{
    cell::{Cell, RefCell},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError},
    time::{Duration, Instant},
};

use webview2_com::{
    take_pwstr, CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, DownloadStartingEventHandler,
    LaunchingExternalUriSchemeEventHandler, Microsoft::Web::WebView2::Win32::*,
    NavigationCompletedEventHandler, NavigationStartingEventHandler,
    NewWindowRequestedEventHandler, PermissionRequestedEventHandler, ProcessFailedEventHandler,
    WebMessageReceivedEventHandler, WebResourceRequestedEventHandler,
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

const CLASS: PCWSTR = w!("WaptextConfig.Local.WebView2");
const PAGE: &str = "about:blank";
const CONTENT: &str = include_str!("index.html");
const MAX_REQUEST: usize = 16 * 1024 * 1024;
type Request = Result<String, &'static str>;
const TIMER: usize = 1;
const TIMEOUT: Duration = Duration::from_secs(40);

// Une fenêtre par thread STA. La procédure Win32 ne possède aucun pointeur vers
// le gestionnaire métier. Les événements COM lui transmettent des données bornées.
thread_local! {
    static VIEW: RefCell<Option<ICoreWebView2Controller>> = const { RefCell::new(None) };
    static CLOSE: Cell<bool> = const { Cell::new(false) };
    static LOADED: Cell<bool> = const { Cell::new(false) };
    static FAILED: Cell<bool> = const { Cell::new(false) };
    static BUSY: Cell<bool> = const { Cell::new(false) };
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

impl Drop for Frame {
    fn drop(&mut self) {
        unsafe {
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
            w!("WAPTEXT Config  ·  Préparation locale"),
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
            WM_CLOSE => {
                // La boucle principale libère le contrôleur hors de ce rappel.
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
        let options: ICoreWebView2EnvironmentOptions =
            CoreWebView2EnvironmentOptions::default().into();
        options.SetAllowSingleSignOnUsingOSPrimaryAccount(false)?;
        options.SetAdditionalBrowserArguments(w!("--disable-background-networking"))?;
        CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            &HSTRING::from(profile),
            &options,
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

fn configure(
    controller: &ICoreWebView2Controller,
    incoming: SyncSender<Request>,
) -> WinResult<ICoreWebView2> {
    unsafe {
        controller
            .cast::<ICoreWebView2Controller4>()?
            .SetAllowExternalDrop(false)?;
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
        settings.SetIsWebMessageEnabled(true)?;

        let extended: ICoreWebView2_4 = view.cast()?;
        // Aucune correspondance dossier/URL. Bloquer les requêtes secondaires
        // y compris celles provenant des workers des versions récentes.
        let mut token = 0;
        if let Ok(recent) = view.cast::<ICoreWebView2_22>() {
            recent.AddWebResourceRequestedFilterWithRequestSourceKinds(
                w!("*"),
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
            )?;
        } else {
            view.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
        }
        let env = extended.Environment()?;
        view.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                if let Some(request) = args {
                    let blocked = env.CreateWebResourceResponse(
                        None,
                        403,
                        w!("Forbidden"),
                        w!("Cache-Control: no-store"),
                    )?;
                    request.SetResponse(&blocked)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
        view.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(|sender, args| {
                if !LOADED.get() {
                    let mut ok = windows::core::BOOL::default();
                    if let Some(event) = args {
                        event.IsSuccess(&mut ok)?
                    }
                    if ok.as_bool() && sender.as_ref().is_some_and(trusted) {
                        LOADED.set(true)
                    } else {
                        FAILED.set(true)
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
        let mut first = true;
        view.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                if let Some(e) = args {
                    // Selon le runtime, l’URI initiale de NavigateToString
                    // désigne le document vide ou le flux HTML interne.
                    let valid = first
                        && read_string(|p| e.Uri(p))
                            .is_ok_and(|url| url == PAGE || url.starts_with("data:text/html"));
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
        view.add_FrameNavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(|_, args| {
                if let Some(e) = args {
                    e.SetCancel(true)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
        view.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(|_, args| {
                if let Some(e) = args {
                    e.SetHandled(true)?;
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
                        // Pas d’identifiant de requête dans le pont. Une seconde
                        // réponse serait interprétée comme celle de la première.
                        if CLOSE.get() || BUSY.replace(true) {
                            return Ok(());
                        }
                        let mut raw = PWSTR::null();
                        let request =
                            if event.TryGetWebMessageAsString(&mut raw).is_err() || raw.is_null() {
                                Err("Envoyez une chaîne JSON.")
                            } else if raw.len() > MAX_REQUEST {
                                windows::Win32::System::Com::CoTaskMemFree(Some(raw.0.cast()));
                                Err("Limite de 16 Mio dépassée.")
                            } else {
                                let text = raw.to_string();
                                windows::Win32::System::Com::CoTaskMemFree(Some(raw.0.cast()));
                                text.map_err(|_| "Texte Unicode incorrect.").and_then(|v| {
                                    if v.len() > MAX_REQUEST {
                                        Err("Limite de 16 Mio dépassée.")
                                    } else {
                                        Ok(v)
                                    }
                                })
                            };
                        if incoming.try_send(request).is_err() {
                            FAILED.set(true);
                        }
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
        view.NavigateToString(&HSTRING::from(CONTENT))?;
        Ok(view)
    }
}

fn runtime_error(error: Error) -> String {
    format!("Microsoft Edge WebView2 indisponible ou incompatible (0x{:08X}). Vérifiez le runtime Evergreen et le profil Windows.", error.code().0)
}

enum State<S> {
    Ready(S),
    Working(Receiver<(S, serde_json::Value)>),
}

// Le travailleur possède la session jusqu’au retour. Fermer la fenêtre
// abandonne le récepteur sans attendre la fin d’une lecture.
fn background<S: Send + 'static>(
    mut session: S,
    text: String,
    analyze: fn(&mut S, &str) -> serde_json::Value,
) -> Result<Receiver<(S, serde_json::Value)>, String> {
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .spawn(move || {
            let reply = analyze(&mut session, &text);
            let _ = tx.send((session, reply));
        })
        .map_err(|_| "Impossible de démarrer l’analyse.")?;
    Ok(rx)
}

pub(super) fn run<S: Send + 'static>(
    initial: S,
    analyze: fn(&mut S, &str) -> serde_json::Value,
    mut native: impl FnMut(HWND, &mut S, &str) -> Option<serde_json::Value>,
) -> Result<(), String> {
    // Le runtime gère son profil InPrivate. Aucun fichier HTML ou script
    // n’est recherché à côté de l’exécutable.
    let profile =
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("Profil local Windows introuvable.")?)
            .join("WaptextConfig.WebView2");
    if CONTENT.trim().is_empty() || CONTENT.encode_utf16().count() > 1024 * 1024 {
        return Err("Interface intégrée absente ou trop volumineuse.".into());
    }
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(runtime_error)?;
    }
    let _apartment = Apartment;
    CLOSE.set(false);
    FAILED.set(false);
    LOADED.set(false);
    BUSY.set(false);
    let mut state = State::Ready(initial);
    let frame = frame().map_err(runtime_error)?;
    let hwnd = frame.handle;
    let started = Instant::now();
    let ready = start(hwnd, &profile).map_err(runtime_error)?;
    let (incoming, requests) = mpsc::sync_channel(1);
    let mut core = None;
    let mut msg = MSG::default();
    loop {
        match unsafe { GetMessageW(&mut msg, None, 0, 0).0 } {
            -1 => return Err("Erreur dans la boucle de messages Windows.".into()),
            0 => return Ok(()),
            _ => (),
        }
        if msg.hwnd != hwnd || msg.message != WM_TIMER || msg.wParam.0 != TIMER {
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            continue;
        }
        if CLOSE.get() {
            return Ok(());
        }
        if FAILED.get() {
            return Err("La page locale WebView2 ne répond plus.".into());
        }
        if !LOADED.get() && started.elapsed() > TIMEOUT {
            return Err("Le démarrage de la page intégrée a dépassé 40 secondes.".into());
        }
        if core.is_none() {
            match ready.try_recv() {
                Ok(result) => {
                    let ctrl = result.map_err(runtime_error)?;
                    VIEW.set(Some(ctrl.clone()));
                    fit(hwnd, &ctrl).map_err(runtime_error)?;
                    core = Some(configure(&ctrl, incoming.clone()).map_err(runtime_error)?);
                    unsafe {
                        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
                    }
                }
                Err(TryRecvError::Disconnected) => {
                    return Err("Démarrage WebView2 interrompu.".into())
                }
                Err(TryRecvError::Empty) => (),
            }
        }
        if !LOADED.get() {
            continue;
        }
        let Some(view) = core.as_ref() else { continue };
        let (session, reply) = match state {
            State::Working(ref results) => match results.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => continue,
                Err(TryRecvError::Disconnected) => return Err("Analyse interrompue.".into()),
            },
            State::Ready(mut session) => {
                let Ok(request) = requests.try_recv() else {
                    state = State::Ready(session);
                    continue;
                };
                if !trusted(view) {
                    return Err("Origine locale requise.".into());
                }
                let reply = match request {
                    Err(message) => serde_json::json!({"ok":false,"error":message}),
                    Ok(text) => {
                        let Some(reply) = native(hwnd, &mut session, &text) else {
                            state = State::Working(background(session, text, analyze)?);
                            continue;
                        };
                        reply
                    }
                };
                (session, reply)
            }
        };
        state = State::Ready(session);
        if CLOSE.get() {
            return Ok(());
        }
        if !trusted(view) {
            return Err("L’interface intégrée a changé.".into());
        }
        BUSY.set(false);
        unsafe {
            view.PostWebMessageAsJson(&HSTRING::from(reply.to_string()))
                .map_err(runtime_error)?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analyse_hors_du_thread_de_fenetre_et_restitution_de_la_session() {
        let caller = std::thread::current().id();
        let results = background(
            (caller, String::new()),
            "vérification".into(),
            |state, raw| {
                assert_ne!(std::thread::current().id(), state.0);
                state.1.push_str(raw);
                serde_json::json!({"ok":true})
            },
        )
        .unwrap();
        let ((origin, text), reply) = results.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(origin, caller);
        assert_eq!(text, "vérification");
        assert_eq!(reply["ok"], true);
    }
}
