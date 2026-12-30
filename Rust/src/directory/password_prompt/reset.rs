//! Assistance facultative de la réinitialisation déléguée.
//! L’aperçu est dessiné dans la boîte native sans texte de fenêtre,
//! presse-papiers, journal ni transmission à la WebView.
use super::*;
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::RECT,
        Graphics::Gdi::{
            BeginPaint, DrawTextW, EndPaint, FillRect, GetSysColorBrush, RedrawWindow,
            COLOR_BTNFACE, DT_CENTER, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, PAINTSTRUCT,
            RDW_ERASE, RDW_INVALIDATE, RDW_UPDATENOW,
        },
    },
};

pub(super) const LENGTH: i32 = 106;
pub(super) const SYMBOLS: i32 = 107;
pub(super) const GENERATE: i32 = 108;
pub(super) const SHOW: i32 = 109;
pub(super) const PREVIEW: i32 = 110;
pub(super) const SAVE: i32 = 111;
pub(super) const SCORE: i32 = 112;
pub(super) const TIMER: usize = 0x7051;

#[derive(Default)]
pub(super) struct Reset {
    generated: Cell<Option<Zeroizing<Vec<u16>>>>,
    pub(super) visible: Cell<bool>,
}

pub(super) unsafe fn setup(dialog: HWND) -> bool {
    let (Ok(length), Ok(preview)) = (
        GetDlgItem(Some(dialog), LENGTH),
        GetDlgItem(Some(dialog), PREVIEW),
    ) else {
        return false;
    };
    SendMessageW(length, EM_SETLIMITTEXT, Some(WPARAM(2)), None);
    let (size, symbols) = crate::prefs::generator_profile(None).unwrap_or((24, true));
    SetDlgItemInt(dialog, LENGTH, size as u32, false).is_ok()
        && CheckDlgButton(
            dialog,
            SYMBOLS,
            if symbols { BST_CHECKED } else { BST_UNCHECKED },
        )
        .is_ok()
        && SetWindowSubclass(preview, Some(paint), 2, 0).as_bool()
}

pub(super) unsafe fn score(dialog: HWND) {
    // Une lecture bornée sans nettoyage réentrant pendant EN_CHANGE.
    let Ok(edit) = GetDlgItem(Some(dialog), NEW) else {
        return;
    };
    let size = GetWindowTextLengthW(edit);
    let status = if size > 0 && size as usize <= LIMIT {
        let mut words = Zeroizing::new(vec![0u16; size as usize + 1]);
        if GetWindowTextW(edit, words.as_mut_slice()) == size {
            super::super::password::generator::composition(&words[..size as usize])
        } else {
            ""
        }
    } else {
        ""
    };
    let _ = SetDlgItemTextW(dialog, SCORE, &HSTRING::from(status));
}

unsafe fn save_rules(dialog: HWND) -> &'static str {
    let size = GetDlgItemInt(dialog, LENGTH, None, false) as usize;
    if !(16..=64).contains(&size) {
        return "Choisissez une longueur de 16 à 64 caractères.";
    }
    let symbols = IsDlgButtonChecked(dialog, SYMBOLS) == BST_CHECKED.0;
    if crate::prefs::generator_profile(Some((size, symbols))).is_ok() {
        "Règles enregistrées pour les prochaines réinitialisations. Le domaine reste décisionnaire."
    } else {
        "Enregistrement des règles non confirmé. Saisie inchangée."
    }
}

unsafe extern "system" fn paint(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    if msg == WM_NCDESTROY {
        let _ = RemoveWindowSubclass(hwnd, Some(paint), id);
    }
    if msg != WM_PAINT {
        return DefSubclassProc(hwnd, msg, wp, lp);
    }
    let mut paint = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut paint);
    let mut rect = RECT::default();
    if GetClientRect(hwnd, &mut rect).is_ok() {
        FillRect(dc, &rect, GetSysColorBrush(COLOR_BTNFACE));
        if let Ok(dialog) = GetParent(hwnd) {
            let ptr = GetWindowLongPtrW(dialog, GWLP_USERDATA) as *const Prompt;
            if let Some(prompt) = ptr.as_ref().filter(|p| !p.change && p.reset.visible.get()) {
                if let Some(mut generated) = prompt.reset.generated.take() {
                    let end = generated.len() - 1;
                    let lines = end.div_ceil(22) as i32;
                    let height = rect.bottom / lines;
                    for (n, line) in generated[..end].chunks_mut(22).enumerate() {
                        rect.top = n as i32 * height;
                        rect.bottom = rect.top + height;
                        DrawTextW(
                            dc,
                            line,
                            &mut rect,
                            DT_NOPREFIX | DT_SINGLELINE | DT_CENTER | DT_VCENTER,
                        );
                    }
                    prompt.reset.generated.set(Some(generated));
                }
            }
        }
    }
    let _ = EndPaint(hwnd, &paint);
    LRESULT(0)
}

unsafe fn repaint(dialog: HWND) {
    if let Ok(hwnd) = GetDlgItem(Some(dialog), PREVIEW) {
        let _ = RedrawWindow(
            Some(hwnd),
            None,
            None,
            RDW_ERASE | RDW_INVALIDATE | RDW_UPDATENOW,
        );
    }
}

impl Reset {
    pub(super) unsafe fn hide(&self, dialog: HWND) {
        if self.visible.replace(false) {
            let _ = KillTimer(Some(dialog), TIMER);
            repaint(dialog);
        }
    }

    pub(super) unsafe fn changed(&self, dialog: HWND) {
        self.hide(dialog);
        if self.generated.take().is_some() {
            let _ = SetDlgItemTextW(dialog, STATUS, w!("Saisie modifiée. Aperçu indisponible."));
        }
    }

    unsafe fn generate(&self, dialog: HWND) -> &'static str {
        self.hide(dialog);
        let length = GetDlgItemInt(dialog, LENGTH, None, false) as usize;
        if !(16..=64).contains(&length) {
            return "Choisissez une longueur de 16 à 64 caractères.";
        }
        let symbols = IsDlgButtonChecked(dialog, SYMBOLS) == BST_CHECKED.0;
        let Some(pass) = super::super::password::generator::generate(length, symbols) else {
            return "Génération impossible. Saisie inchangée.";
        };
        self.generated.set(None);
        for id in [NEW, REPEAT] {
            let result = SetDlgItemTextW(dialog, id, PCWSTR(pass.as_ptr()));
            if result.is_err() || !read(dialog, id).is_ok_and(|v| v.as_slice() == &pass[..length]) {
                scrub(dialog);
                return "Remplissage impossible. Recommencez ou saisissez le mot de passe.";
            }
            if let Ok(edit) = GetDlgItem(Some(dialog), id) {
                SendMessageW(edit, EM_EMPTYUNDOBUFFER, None, None);
            }
        }
        self.generated.set(Some(pass));
        "Mot de passe généré. Utilisez Aperçu à l’abri des regards avant de valider."
    }

    unsafe fn preview(&self, dialog: HWND) -> &'static str {
        if self.visible.get() {
            self.hide(dialog);
            return "Aperçu masqué.";
        }
        let Some(pass) = self.generated.take() else {
            return "L’aperçu est réservé au mot de passe généré et non modifié.";
        };
        if ![NEW, REPEAT]
            .into_iter()
            .all(|id| read(dialog, id).is_ok_and(|v| v.as_slice() == &pass[..pass.len() - 1]))
        {
            return "Saisie modifiée. Aperçu indisponible.";
        }
        self.generated.set(Some(pass));
        if SetTimer(Some(dialog), TIMER, 8000, None) == 0 {
            return "Aperçu indisponible.";
        }
        self.visible.set(true);
        repaint(dialog);
        "Aperçu pendant 8 secondes. Cliquez de nouveau pour le masquer."
    }

    pub(super) unsafe fn command(&self, dialog: HWND, action: i32) {
        let status = match action {
            GENERATE => self.generate(dialog),
            SAVE => {
                self.hide(dialog);
                save_rules(dialog)
            }
            _ => self.preview(dialog),
        };
        let _ = SetDlgItemTextW(dialog, STATUS, &HSTRING::from(status));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe fn check_controls(hwnd: HWND, prompt: &Prompt) -> bool {
        let click = |id: i32| SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(id as usize)), None);
        if ![GENERATE, SHOW, LENGTH, SYMBOLS, PREVIEW, SCORE, SAVE]
            .into_iter()
            .all(|id| GetDlgItem(Some(hwnd), id).is_ok() != prompt.change)
        {
            return false;
        }
        click(SHOW);
        if prompt.reset.visible.get() {
            return false;
        }
        if prompt.change {
            click(GENERATE);
            return read(hwnd, NEW).is_err() && read(hwnd, REPEAT).is_err();
        }
        if SetDlgItemInt(hwnd, LENGTH, 12, false).is_err() {
            return false;
        }
        click(GENERATE);
        if read(hwnd, NEW).is_ok() || SetDlgItemInt(hwnd, LENGTH, 24, false).is_err() {
            return false;
        }
        click(GENERATE);
        if !collect(hwnd, false).is_ok_and(|v| v.new.len() == 24 && v.must_change)
            || prompt.reset.visible.get()
            || !GetDlgItem(Some(hwnd), SCORE).is_ok_and(|c| GetWindowTextLengthW(c) > 0)
        {
            return false;
        }
        click(SHOW);
        if !prompt.reset.visible.get()
            || !GetDlgItem(Some(hwnd), PREVIEW).is_ok_and(|c| GetWindowTextLengthW(c) == 0)
        {
            return false;
        }
        SendMessageW(hwnd, WM_TIMER, Some(WPARAM(TIMER)), None);
        if prompt.reset.visible.get() {
            return false;
        }
        click(SHOW);
        clear(hwnd, REPEAT);
        if prompt.reset.visible.get() {
            return false;
        }
        click(SHOW);
        !prompt.reset.visible.get() && prompt.accepted.take().is_none()
    }

    // Fermer au cours de l’initialisation, sans afficher le dialogue ni
    // transmettre de secret à un autre processus ou à un annuaire.
    unsafe extern "system" fn probe(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> isize {
        let result = dialog_proc(hwnd, msg, wp, lp);
        if msg == WM_INITDIALOG {
            if result == 1 && check_controls(hwnd, &*(lp.0 as *const Prompt)) {
                SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(IDCANCEL.0 as usize)), None);
            } else {
                let _ = EndDialog(hwnd, FAILURE);
            }
            return 1;
        }
        result
    }

    #[test]
    fn only_a_generated_and_unedited_reset_can_be_previewed() {
        let owner = unsafe {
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
        }
        .unwrap();
        let ok = [false, true]
            .into_iter()
            .all(|change| matches!(show(owner, "exemple", change, Some(probe)), Ok(None)));
        unsafe {
            let _ = DestroyWindow(owner);
        }
        assert!(ok);
    }
}
