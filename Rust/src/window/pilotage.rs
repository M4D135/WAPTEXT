//! Seule la vue locale authentifiée peut répondre. Une demande de premier plan
//! reste soumise à Windows. Ne jamais forcer le focus ni démasquer la session.
use super::*;
use crate::controller::relais::navigation::Requete;
use webview2_com::ExecuteScriptCompletedHandler;

pub(super) fn afficher(hwnd: HWND, view: &ICoreWebView2, demande: Requete) {
    if !demande.valide() || !trusted(view) {
        return;
    }
    unsafe {
        if let Some(texte) = &demande.confirmation {
            if MessageBoxW(
                Some(hwnd),
                &HSTRING::from(texte),
                w!("WAPTEXT · Rapprochement local"),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
            ) != IDYES
            {
                demande.finir(false);
                return;
            }
            if !demande.valide() || CLOSE.get() || !trusted(view) {
                return;
            }
        }
        let script = demande.script();
        let callback = ExecuteScriptCompletedHandler::create(Box::new(move |hr, resultat| {
            let mut ok = hr.is_ok()
                && resultat == "true"
                && demande.valide()
                && !CLOSE.get()
                && !FAILED.get();
            if ok && demande.focus() {
                if IsIconic(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                }
                let _ = SetForegroundWindow(hwnd);
                ok = GetForegroundWindow() == hwnd;
            }
            demande.finir(ok);
            Ok(())
        }));
        // Un échec COM laisse le canal de réponse fermé. Le contrôleur refuse le geste.
        let _ = view.ExecuteScript(&HSTRING::from(script), &callback);
    }
}
