//! Un seul contrôle Windows en lecture seule. Pas de WebView, de navigation,
//! de formulaire ni de voie de retour vers le contrôleur de la console.
use super::*;
use crate::controller::seconde::{Lien, Ordre, Vue};
use windows::Win32::{
    Graphics::Gdi::InvalidateRect,
    UI::{Controls::*, HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::SetFocus},
};

const CLASSE: PCWSTR = w!("DEMO00.WAPTEXT.Consultation");
thread_local! { static FERMETURE: Cell<bool> = const { Cell::new(false) }; }

fn ajuster(h: HWND, liste: HWND) -> WinResult<()> {
    unsafe {
        let mut r = RECT::default();
        GetClientRect(h, &mut r)?;
        MoveWindow(liste, 0, 0, r.right, r.bottom, true)
    }
}
extern "system" fn procedure(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_INITMENUPOPUP => super::placement::preparer(h, wp),
            WM_SYSCOMMAND if super::placement::commande(h, wp) => return LRESULT(0),
            WM_CLOSE => {
                // Invalider le suivi dans la pompe de messages principale.
                let _ = ShowWindow(h, SW_HIDE);
                FERMETURE.set(true);
                return LRESULT(0);
            }
            WM_SIZE | WM_SETFOCUS => {
                if let Ok(liste) = GetWindow(h, GW_CHILD) {
                    if msg == WM_SIZE {
                        let _ = ajuster(h, liste);
                    } else {
                        let _ = SetFocus(Some(liste));
                    }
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

#[derive(Default)]
pub(super) struct Fenetre {
    classe: Option<HINSTANCE>,
    cadre: Option<HWND>,
    liste: Option<HWND>,
    colonnes: usize,
}

impl Drop for Fenetre {
    fn drop(&mut self) {
        self.fermer();
        if let Some(instance) = self.classe.take() {
            unsafe {
                let _ = UnregisterClassW(CLASSE, Some(instance));
            }
        }
    }
}

impl Fenetre {
    pub(super) fn cadre(&self) -> Option<HWND> {
        self.cadre
    }
    pub(super) fn fermer(&mut self) {
        self.liste = None;
        self.colonnes = 0;
        if let Some(h) = self.cadre.take() {
            unsafe {
                let _ = DestroyWindow(h);
            }
        }
    }
    fn creer(&mut self, principal: HWND) -> WinResult<(HWND, HWND)> {
        if let (Some(h), Some(liste)) = (self.cadre, self.liste) {
            return Ok((h, liste));
        }
        unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None)?.0);
            if self.classe.is_none() {
                let initialiser = INITCOMMONCONTROLSEX {
                    dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
                    dwICC: ICC_LISTVIEW_CLASSES,
                };
                InitCommonControlsEx(&initialiser).ok()?;
                let classe = WNDCLASSW {
                    hInstance: instance,
                    lpszClassName: CLASSE,
                    lpfnWndProc: Some(procedure),
                    hCursor: LoadCursorW(None, IDC_ARROW)?,
                    hIcon: LoadIconW(Some(instance), PCWSTR(1 as *const u16))
                        .or_else(|_| LoadIconW(None, IDI_APPLICATION))?,
                    ..Default::default()
                };
                if RegisterClassW(&classe) == 0 {
                    return Err(Error::from_win32());
                }
                self.classe = Some(instance);
            }
            let h = CreateWindowExW(
                Default::default(),
                CLASSE,
                w!("WAPTEXT · Lecture seule"),
                WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                980,
                590,
                Some(principal),
                None,
                Some(instance),
                None,
            )?;
            self.cadre = Some(h);
            let style =
                WINDOW_STYLE(LVS_REPORT | LVS_NOSORTHEADER | LVS_SINGLESEL | LVS_SHOWSELALWAYS);
            let liste = CreateWindowExW(
                Default::default(),
                WC_LISTVIEWW,
                w!("Lecture seule"),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | style,
                0,
                0,
                1,
                1,
                Some(h),
                None,
                Some(instance),
                None,
            )?;
            self.liste = Some(liste);
            ajuster(h, liste)?;
            envoyer(
                liste,
                LVM_SETEXTENDEDLISTVIEWSTYLE,
                0,
                (LVS_EX_DOUBLEBUFFER | LVS_EX_FULLROWSELECT | LVS_EX_GRIDLINES) as isize,
            );
            Ok((h, liste))
        }
    }
    pub(super) fn suivre(&mut self, principal: HWND, lien: &Lien) -> WinResult<()> {
        if FERMETURE.replace(false) {
            lien.fermer();
        }
        let (vue, ouvrir) = match lien.prendre() {
            None => return Ok(()),
            Some(Ordre::Fermer) => {
                self.fermer();
                return Ok(());
            }
            Some(Ordre::Afficher(v)) => (v, true),
            Some(Ordre::Actualiser(v)) if self.cadre.is_some() => (v, false),
            Some(_) => return Ok(()),
        };
        let (h, liste) = self.creer(principal)?;
        let titre = HSTRING::from(format!("WAPTEXT · {} · Lecture seule", vue.titre));
        unsafe {
            SetWindowTextW(h, &titre)?;
            envoyer(liste, WM_SETREDRAW, 0, 0);
            self.remplir(liste, vue, ouvrir)?;
            envoyer(liste, WM_SETREDRAW, 1, 0);
            let _ = InvalidateRect(Some(liste), None, true);
            if ouvrir {
                let _ = ShowWindow(h, SW_RESTORE);
                let _ = SetForegroundWindow(h);
                let _ = SetFocus(Some(liste));
            }
        }
        Ok(())
    }
    fn remplir(&mut self, liste: HWND, vue: Vue, ouvrir: bool) -> WinResult<()> {
        let haut = envoyer(liste, LVM_GETTOPINDEX, 0, 0).max(0) as usize;
        envoyer(liste, LVM_DELETEALLITEMS, 0, 0);
        if ouvrir || self.colonnes != vue.colonnes.len() {
            for _ in 0..self.colonnes {
                envoyer(liste, LVM_DELETECOLUMN, 0, 0);
            }
            let dpi = unsafe { GetDpiForWindow(liste) }.max(96) as i32;
            for (i, (nom, largeur)) in vue.colonnes.iter().enumerate() {
                let mut texte: Vec<_> = nom.encode_utf16().chain([0]).collect();
                let colonne = LVCOLUMNW {
                    mask: LVCF_TEXT | LVCF_WIDTH,
                    cx: *largeur * dpi / 96,
                    pszText: PWSTR(texte.as_mut_ptr()),
                    ..Default::default()
                };
                if envoyer(
                    liste,
                    LVM_INSERTCOLUMNW,
                    i,
                    std::ptr::addr_of!(colonne) as isize,
                ) == -1
                {
                    return Err(Error::from_win32());
                }
            }
            self.colonnes = vue.colonnes.len();
        }
        for (i, ligne) in vue.lignes.iter().enumerate() {
            for (j, cellule) in ligne.iter().enumerate() {
                let mut texte: Vec<_> = cellule.encode_utf16().chain([0]).collect();
                let item = LVITEMW {
                    mask: LVIF_TEXT,
                    iItem: i as i32,
                    iSubItem: j as i32,
                    pszText: PWSTR(texte.as_mut_ptr()),
                    ..Default::default()
                };
                let p = std::ptr::addr_of!(item) as isize;
                let rate = if j == 0 {
                    envoyer(liste, LVM_INSERTITEMW, 0, p) == -1
                } else {
                    envoyer(liste, LVM_SETITEMTEXTW, i, p) == 0
                };
                if rate {
                    return Err(Error::from_win32());
                }
            }
        }
        if !ouvrir && haut > 0 && haut < vue.lignes.len() {
            envoyer(liste, LVM_ENSUREVISIBLE, haut, 0);
        }
        Ok(())
    }
}

// SendMessageW est synchrone. Les textes UTF-16 et structures restent vivants
// jusqu’au retour du contrôle et ne sont jamais transmis à une autre fenêtre.
fn envoyer(h: HWND, message: u32, w: usize, l: isize) -> isize {
    unsafe { SendMessageW(h, message, Some(WPARAM(w)), Some(LPARAM(l))).0 }
}
