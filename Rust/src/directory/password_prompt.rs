//! Dialogue modal Win32, créé par le contrôleur hors des rappels WebView2.
//! Seule la cible est placée dans le modèle. Aucun secret sérialisable.
use std::cell::Cell;
use windows::{
    core::{w, HSTRING},
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM},
        System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentProcessId},
        UI::{
            Controls::{
                CheckDlgButton, IsDlgButtonChecked, BST_CHECKED, BST_UNCHECKED, EM_EMPTYUNDOBUFFER,
                EM_GETPASSWORDCHAR, EM_SETLIMITTEXT, EM_SETPASSWORDCHAR,
            },
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
};
use zeroize::Zeroizing;

mod reset;

const OLD: i32 = 101;
const NEW: i32 = 102;
const REPEAT: i32 = 103;
const MUST_CHANGE: i32 = 104;
const STATUS: i32 = 105;
const LIMIT: usize = 256;
const FAILURE: isize = -2;
const UNAVAILABLE: &str = "Impossible d’ouvrir la saisie sécurisée Windows. Aucune modification.";

pub(super) struct Passwords {
    pub(super) old: Zeroizing<Vec<u16>>,
    pub(super) new: Zeroizing<Vec<u16>>,
    pub(super) must_change: bool,
}

struct Prompt {
    change: bool,
    handling: Cell<bool>,
    accepted: Cell<Option<Passwords>>,
    reset: reset::Reset,
}

// DLGTEMPLATE standard. Le gestionnaire Windows fournit la navigation
// Tab/Maj+Tab, les accélérateurs, les noms accessibles et la touche Échap.
fn template(label: &str, change: bool) -> Vec<u32> {
    const BUTTON: u16 = 0x80;
    const EDIT: u16 = 0x81;
    const STATIC: u16 = 0x82;
    let title = if change {
        "Changer le mot de passe Active Directory"
    } else {
        "Réinitialiser le mot de passe Active Directory"
    };
    let style =
        (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_SETFONT | DS_MODALFRAME | DS_CENTER) as u32;
    let height = if change { 214 } else { 294 };
    let mut words = vec![
        style as u16,
        (style >> 16) as u16,
        0,
        0,
        0,
        0,
        0,
        316,
        height,
        0,
        0,
    ];
    words.extend(title.encode_utf16().chain([0, 9]));
    words.extend("Segoe UI".encode_utf16().chain([0]));
    let mut add = |class: u16, id: i32, extra: u32, bounds: [u16; 4], text: &str| {
        // Chaque DLGITEMTEMPLATE commence sur une frontière de DWORD.
        if words.len() % 2 != 0 {
            words.push(0);
        }
        let style = (WS_CHILD | WS_VISIBLE).0 | extra;
        words[4] += 1;
        words.extend([style as u16, (style >> 16) as u16, 0, 0]);
        words.extend(bounds);
        words.extend([id as u16, 0xffff, class]);
        words.extend(text.encode_utf16().chain([0, 0]));
    };
    let target = format!("Compte Active Directory · {}", label.replace('&', "&&"));
    add(STATIC, -1, 0, [12, 9, 292, 26], &target);
    let note = if change {
        "Saisissez le mot de passe actuel du compte, puis le nouveau deux fois."
    } else {
        "Attention, la réinitialisation invalide le mot de passe actuel. L’accès à certains fichiers chiffrés peut être perdu."
    };
    add(STATIC, -1, 0, [12, 36, 292, 23], note);
    let mut y = 62;
    for (id, caption) in [
        (OLD, "Mot de passe &actuel"),
        (NEW, "&Nouveau mot de passe"),
        (REPEAT, "&Répétez le nouveau mot de passe"),
    ] {
        if id == OLD && !change {
            continue;
        }
        add(STATIC, -1, 0, [12, y, 292, 11], caption);
        add(
            EDIT,
            id,
            (WS_TABSTOP | WS_BORDER).0 | (ES_AUTOHSCROLL | ES_PASSWORD) as u32,
            [12, y + 11, 292, 16],
            "",
        );
        y += 32;
    }
    if !change {
        add(STATIC, -1, 0, [12, y + 3, 73, 12], "&Longueur (16–64)");
        add(
            EDIT,
            reset::LENGTH,
            (WS_TABSTOP | WS_BORDER).0 | ES_NUMBER as u32,
            [85, y, 23, 16],
            "24",
        );
        add(
            BUTTON,
            reset::SYMBOLS,
            WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32,
            [114, y, 61, 16],
            "&Symboles",
        );
        add(
            BUTTON,
            reset::GENERATE,
            WS_TABSTOP.0,
            [178, y, 54, 18],
            "&Générer",
        );
        add(
            BUTTON,
            reset::SHOW,
            WS_TABSTOP.0,
            [236, y, 68, 18],
            "A&perçu 8 s",
        );
        add(
            BUTTON,
            reset::SAVE,
            WS_TABSTOP.0,
            [12, y + 21, 103, 16],
            "&Mémoriser les règles",
        );
        add(
            STATIC,
            -1,
            0,
            [120, y + 23, 184, 15],
            "Longueur et symboles sur ce profil Windows",
        );
        add(STATIC, reset::SCORE, 0, [12, y + 39, 292, 12], "");
        add(STATIC, reset::PREVIEW, 0, [12, y + 51, 292, 41], "");
        y += 93;
        add(
            BUTTON,
            MUST_CHANGE,
            WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32,
            [12, y, 292, 14],
            "Exiger le &changement à la prochaine connexion",
        );
        y += 19;
    }
    add(STATIC, STATUS, 0, [12, y, 292, 22], "");
    add(
        BUTTON,
        IDOK.0,
        WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32,
        [117, height - 29, 109, 18],
        if change {
            "&Valider le changement"
        } else {
            "&Valider la réinitialisation"
        },
    );
    add(
        BUTTON,
        IDCANCEL.0,
        WS_TABSTOP.0,
        [232, height - 29, 72, 18],
        "Annuler",
    );
    // Aligner également la base du modèle. La cible Windows est little endian.
    words
        .chunks(2)
        .map(|p| u32::from(p[0]) | (u32::from(p.get(1).copied().unwrap_or(0)) << 16))
        .collect()
}

unsafe extern "system" fn masked(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    match msg {
        WM_COPY | WM_CUT | WM_CONTEXTMENU | EM_SETPASSWORDCHAR => return LRESULT(0),
        WM_NCDESTROY => {
            let _ = RemoveWindowSubclass(hwnd, Some(masked), id);
        }
        _ => (),
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}

unsafe fn setup(dialog: HWND, change: bool) -> bool {
    for id in [OLD, NEW, REPEAT] {
        if id == OLD && !change {
            continue;
        }
        let Ok(edit) = GetDlgItem(Some(dialog), id) else {
            return false;
        };
        if GetWindowLongW(edit, GWL_STYLE) & ES_PASSWORD == 0
            || SendMessageW(edit, EM_GETPASSWORDCHAR, None, None).0 == 0
            || !SetWindowSubclass(edit, Some(masked), 1, 0).as_bool()
        {
            return false;
        }
        // Un caractère de garde permet de refuser un collage trop long
        // au lieu de soumettre silencieusement les 256 premières unités.
        SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(LIMIT + 1)), None);
    }
    change || (CheckDlgButton(dialog, MUST_CHANGE, BST_CHECKED).is_ok() && reset::setup(dialog))
}

unsafe fn clear(dialog: HWND, id: i32) {
    if let Ok(edit) = GetDlgItem(Some(dialog), id) {
        let _ = SetWindowTextW(edit, w!(""));
        SendMessageW(edit, EM_EMPTYUNDOBUFFER, None, None);
    }
}

unsafe fn scrub(dialog: HWND) {
    for id in [OLD, NEW, REPEAT] {
        clear(dialog, id);
    }
}

unsafe fn close(dialog: HWND, result: isize) {
    scrub(dialog);
    let _ = EndDialog(dialog, result);
}

type Invalid = (i32, &'static str);

unsafe fn read(dialog: HWND, id: i32) -> Result<Zeroizing<Vec<u16>>, Invalid> {
    let edit = GetDlgItem(Some(dialog), id).map_err(|_| (id, UNAVAILABLE))?;
    let count = GetWindowTextLengthW(edit);
    if count <= 0 {
        return Err((id, "Renseignez tous les champs de mot de passe."));
    }
    // WM_SETTEXT peut dépasser la limite de saisie d'un EDIT.
    if count as usize > LIMIT {
        clear(dialog, id);
        return Err((id, "Saisie trop longue. Limite de 256 unités UTF-16."));
    }
    let mut value = Zeroizing::new(vec![0u16; count as usize + 1]);
    let copied = GetWindowTextW(edit, value.as_mut_slice());
    if copied != count || GetWindowTextLengthW(edit) != count {
        return Err((id, "Saisie incomplète. Vérifiez le champ et recommencez."));
    }
    value.truncate(count as usize);
    if value.contains(&0) || char::decode_utf16(value.iter().copied()).any(|c| c.is_err()) {
        clear(dialog, id);
        return Err((id, "Caractère non valide. Recommencez la saisie."));
    }
    Ok(value)
}

unsafe fn collect(dialog: HWND, change: bool) -> Result<Passwords, Invalid> {
    let old = if change {
        read(dialog, OLD)?
    } else {
        Zeroizing::new(Vec::new())
    };
    let new = read(dialog, NEW)?;
    let repeat = read(dialog, REPEAT)?;
    if new.as_slice() != repeat.as_slice() {
        clear(dialog, REPEAT);
        return Err((
            REPEAT,
            "Les deux saisies du nouveau mot de passe sont différentes.",
        ));
    }
    let must_change = if change {
        false
    } else {
        if GetDlgItem(Some(dialog), MUST_CHANGE).is_err() {
            return Err((MUST_CHANGE, UNAVAILABLE));
        }
        let checked = IsDlgButtonChecked(dialog, MUST_CHANGE);
        if checked != BST_CHECKED.0 && checked != BST_UNCHECKED.0 {
            return Err((MUST_CHANGE, UNAVAILABLE));
        }
        checked == BST_CHECKED.0
    };
    Ok(Passwords {
        old,
        new,
        must_change,
    })
}

unsafe extern "system" fn dialog_proc(dialog: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> isize {
    if msg == WM_INITDIALOG {
        if lp.0 == 0 || GetWindowLongPtrW(dialog, GWLP_USERDATA) != 0 {
            return 0;
        }
        SetWindowLongPtrW(dialog, GWLP_USERDATA, lp.0 as _);
        if GetWindowLongPtrW(dialog, GWLP_USERDATA) as isize != lp.0
            || !setup(dialog, (*(lp.0 as *const Prompt)).change)
        {
            SetWindowLongPtrW(dialog, GWLP_USERDATA, 0);
            close(dialog, FAILURE);
            return 0;
        }
        return 1;
    }
    if msg == WM_DESTROY {
        // La fenêtre propriétaire peut aussi disparaître en cours de saisie.
        scrub(dialog);
        return 0;
    }
    if msg == WM_NCDESTROY {
        SetWindowLongPtrW(dialog, GWLP_USERDATA, 0);
        return 0;
    }
    // DialogBoxIndirectParamW reste synchrone. La structure vit sur le fil
    // du dialogue jusqu’à son retour, y compris pendant les notifications.
    let ptr = GetWindowLongPtrW(dialog, GWLP_USERDATA) as *const Prompt;
    let Some(prompt) = ptr.as_ref() else { return 0 };
    if !prompt.change {
        if (msg == WM_TIMER && wp.0 == reset::TIMER)
            || (msg == WM_ACTIVATE && wp.0 & 0xffff == WA_INACTIVE as usize)
            || (msg == WM_ACTIVATEAPP && wp.0 == 0)
        {
            prompt.reset.hide(dialog);
        }
        if msg == WM_COMMAND
            && wp.0 >> 16 == EN_CHANGE as usize
            && matches!((wp.0 & 0xffff) as i32, NEW | REPEAT)
        {
            prompt.reset.changed(dialog);
            if (wp.0 & 0xffff) as i32 == NEW {
                reset::score(dialog);
            }
        }
    }
    let action = match msg {
        WM_CLOSE => IDCANCEL.0,
        WM_COMMAND if (wp.0 >> 16) == BN_CLICKED as usize => (wp.0 & 0xffff) as i32,
        _ => return 0,
    };
    let generate = !prompt.change && matches!(action, reset::GENERATE | reset::SHOW | reset::SAVE);
    if action != IDCANCEL.0 && action != IDOK.0 && !generate {
        return 0;
    }
    if prompt.handling.replace(true) {
        return 1;
    }
    if generate {
        prompt.reset.command(dialog, action);
        prompt.handling.set(false);
        return 1;
    }
    prompt.reset.hide(dialog);
    if action == IDCANCEL.0 {
        close(dialog, IDCANCEL.0 as isize);
    } else {
        match collect(dialog, prompt.change) {
            Ok(values) => {
                prompt.accepted.set(Some(values));
                close(dialog, IDOK.0 as isize);
            }
            Err((id, reason)) => {
                if let Ok(edit) = GetDlgItem(Some(dialog), id) {
                    let _ = SetDlgItemTextW(dialog, STATUS, &HSTRING::from(reason));
                    let _ = PostMessageW(
                        Some(dialog),
                        WM_NEXTDLGCTL,
                        WPARAM(edit.0 as usize),
                        LPARAM(1),
                    );
                    prompt.handling.set(false);
                } else {
                    close(dialog, FAILURE);
                }
            }
        }
    }
    1
}

pub(super) fn ask(owner: HWND, label: &str, change: bool) -> Result<Option<Passwords>, String> {
    show(owner, label, change, Some(dialog_proc))
}

fn show(
    owner: HWND,
    label: &str,
    change: bool,
    proc: DLGPROC,
) -> Result<Option<Passwords>, String> {
    if label.trim().is_empty()
        || label.chars().count() > 64
        || label.chars().any(|c| {
            c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
    {
        return Err("Compte utilisateur non identifiable dans la boîte de dialogue.".into());
    }
    let prompt = Prompt {
        change,
        handling: Cell::new(false),
        accepted: Cell::new(None),
        reset: reset::Reset::default(),
    };
    let layout = template(label, change);
    unsafe {
        let mut pid = 0u32;
        if owner.0.is_null()
            || GetWindowThreadProcessId(owner, Some(&mut pid)) == 0
            || pid != GetCurrentProcessId()
        {
            return Err(UNAVAILABLE.into());
        }
        let instance = GetModuleHandleW(None).map_err(|_| UNAVAILABLE)?;
        let result = DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)),
            layout.as_ptr().cast(),
            Some(owner),
            proc,
            LPARAM(std::ptr::from_ref(&prompt) as isize),
        );
        match result {
            n if n == IDOK.0 as isize => prompt
                .accepted
                .take()
                .map(Some)
                .ok_or_else(|| UNAVAILABLE.into()),
            n if n == IDCANCEL.0 as isize => Ok(None),
            _ => Err(UNAVAILABLE.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::mpsc,
        thread,
        time::{Duration, Instant},
    };
    use windows::Win32::{System::Threading::GetCurrentThreadId, UI::Controls::EM_GETLIMITTEXT};

    // La vraie procédure reçoit Init, Valider puis Annuler, sans saisir
    // de caractère. EndDialog pendant WM_INITDIALOG évite de montrer la
    // fenêtre, y compris sur un runner Windows sans bureau interactif.
    unsafe extern "system" fn empty_dialog(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> isize {
        let reply = dialog_proc(hwnd, msg, wp, lp);
        if msg != WM_INITDIALOG {
            return reply;
        }
        let prompt = &*(lp.0 as *const Prompt);
        let mode = prompt.change;
        let owner_ok = GetWindow(hwnd, GW_OWNER).is_ok_and(|owner| {
            let mut pid = 0;
            let thread = GetWindowThreadProcessId(owner, Some(&mut pid));
            pid == GetCurrentProcessId() && thread != 0 && thread != GetCurrentThreadId()
        });
        let controls = [OLD, NEW, REPEAT].into_iter().all(|id| {
            let edit = GetDlgItem(Some(hwnd), id);
            if id == OLD && !mode {
                return edit.is_err();
            }
            edit.is_ok_and(|edit| {
                GetWindowLongW(edit, GWL_STYLE) & ES_PASSWORD != 0
                    && GetWindowTextLengthW(edit) == 0
                    && SendMessageW(edit, EM_GETLIMITTEXT, None, None).0 == (LIMIT + 1) as isize
            })
        });
        let checked = GetDlgItem(Some(hwnd), MUST_CHANGE).is_ok() != mode
            && (mode || IsDlgButtonChecked(hwnd, MUST_CHANGE) == BST_CHECKED.0);
        let command = |id: i32| SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(id as usize)), None);
        if reply == 1 && owner_ok && controls && checked {
            command(IDOK.0);
            let error_shown =
                GetDlgItem(Some(hwnd), STATUS).is_ok_and(|status| GetWindowTextLengthW(status) > 0);
            if error_shown && !prompt.handling.get() && prompt.accepted.take().is_none() {
                command(IDCANCEL.0);
                if prompt.handling.get() {
                    return 1;
                }
            }
        }
        let _ = EndDialog(hwnd, FAILURE);
        1
    }

    fn two_threads() -> bool {
        let Ok(owner) = (unsafe {
            CreateWindowExW(
                Default::default(),
                w!("STATIC"),
                w!("Test local"),
                WS_POPUP,
                0,
                0,
                200,
                120,
                None,
                None,
                None,
                None,
            )
        }) else {
            return false;
        };
        let address = owner.0 as usize;
        let worker = thread::spawn(move || {
            [false, true].into_iter().all(|mode| {
                matches!(
                    show(HWND(address as *mut _), "exemple", mode, Some(empty_dialog)),
                    Ok(None)
                )
            })
        });
        let start = Instant::now();
        let mut msg = MSG::default();
        while !worker.is_finished() && start.elapsed() < Duration::from_secs(8) {
            unsafe {
                if PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            thread::sleep(Duration::from_millis(2));
        }
        let ok = worker.is_finished() && worker.join().unwrap_or(false);
        unsafe {
            let _ = DestroyWindow(owner);
        }
        ok
    }

    #[test]
    fn native_empty_password_is_rejected_then_cancelled_across_threads() {
        let (tx, rx) = mpsc::sync_channel(1);
        thread::spawn(move || {
            let _ = tx.send(two_threads());
        });
        assert_eq!(rx.recv_timeout(Duration::from_secs(12)), Ok(true));
    }

    #[test]
    fn invalid_owner_or_label_never_opens_a_prompt() {
        for label in ["", "exemple", "a\nb", "a\u{202e}b", &"a".repeat(65)] {
            assert!(ask(HWND::default(), label, false).is_err());
        }
    }
}
