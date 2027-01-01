//! Les deux cadres Windows gardent le comportement de leur barre de titre.
//! Le menu système (Alt+Espace) place uniquement le cadre que l'on manipule.
use super::*;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};

const BASE: usize = 0x5800;
pub(super) fn centrer(h: HWND) {
    let _ = placer(h, WPARAM(BASE + 16 * (NOMS.len() - 1)));
}
const NOMS: &[&str] = &[
    "Moitié gauche",
    "Moitié droite",
    "Moitié haute",
    "Moitié basse",
    "Quart supérieur gauche",
    "Quart supérieur droit",
    "Quart inférieur gauche",
    "Quart inférieur droit",
    "Deux tiers à gauche",
    "Dernier tiers à droite",
    "Premier tiers à gauche",
    "Deux tiers à droite",
    "Centrer",
];
thread_local! {
    static CADRES: Cell<[Option<HWND>; 2]> = const { Cell::new([None, None]) };
}

pub(super) fn ajouter(h: HWND) -> WinResult<()> {
    unsafe {
        let menu = GetSystemMenu(h, false);
        if menu.0.is_null() {
            return Err(Error::from_win32());
        }
        let liste = CreatePopupMenu()?;
        let remplir = || -> WinResult<()> {
            for (i, nom) in NOMS.iter().enumerate() {
                AppendMenuW(liste, MF_STRING, BASE + i * 16, &HSTRING::from(*nom))?;
            }
            AppendMenuW(menu, MF_POPUP, liste.0 as usize, w!("Placer cette fenêtre"))
        };
        let res = remplir();
        if res.is_err() {
            let _ = DestroyMenu(liste);
        }
        res
    }
}

pub(super) fn actualiser(principal: HWND, autre: Option<HWND>, actif: bool) {
    let apres = if actif {
        [Some(principal), autre]
    } else {
        [None, None]
    };
    let mut avant = CADRES.get();
    for i in 0..2 {
        if avant[i] == apres[i] {
            continue;
        }
        // Un cadre détruit a déjà libéré son menu. Ne jamais viser une poignée recyclée.
        if !actif && avant[i].is_some() && avant[i] == [Some(principal), autre][i] {
            unsafe {
                let _ = GetSystemMenu(avant[i].unwrap(), true);
            }
        }
        avant[i] = apres[i].filter(|&h| ajouter(h).is_ok());
    }
    CADRES.set(avant);
}

pub(super) fn commande(h: HWND, wp: WPARAM) -> bool {
    CADRES.get().contains(&Some(h)) && placer(h, wp)
}

pub(super) fn placer(h: HWND, wp: WPARAM) -> bool {
    if !(BASE..BASE + 16 * NOMS.len()).contains(&wp.0) {
        return false;
    }
    let i = (wp.0 - BASE) / 16;
    unsafe {
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let ecran = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        let mut avant = RECT::default();
        if !GetMonitorInfoW(ecran, &mut info).as_bool() || GetWindowRect(h, &mut avant).is_err() {
            return false;
        }
        let r = info.rcWork;
        let (w, hgt) = (r.right - r.left, r.bottom - r.top);
        if w <= 0 || hgt <= 0 {
            return false;
        }
        let (x, y, largeur, hauteur) = match i {
            0 => (0, 0, w / 2, hgt),
            1 => (w / 2, 0, w - w / 2, hgt),
            2 => (0, 0, w, hgt / 2),
            3 => (0, hgt / 2, w, hgt - hgt / 2),
            4..=7 => {
                let x = if i % 2 == 0 { 0 } else { w / 2 };
                let y = if i < 6 { 0 } else { hgt / 2 };
                (
                    x,
                    y,
                    if x == 0 { w / 2 } else { w - x },
                    if y == 0 { hgt / 2 } else { hgt - y },
                )
            }
            8 => (0, 0, w * 2 / 3, hgt),
            9 => (w * 2 / 3, 0, w - w * 2 / 3, hgt),
            10 => (0, 0, w / 3, hgt),
            11 => (w / 3, 0, w - w / 3, hgt),
            _ => {
                let a = (avant.right - avant.left).clamp(1, w);
                let b = (avant.bottom - avant.top).clamp(1, hgt);
                ((w - a) / 2, (hgt - b) / 2, a, b)
            }
        };
        let main = CADRES.get()[0] == Some(h);
        let largeur = largeur.max(if main { 780 } else { 280 }).min(w);
        let hauteur = hauteur.max(if main { 510 } else { 180 }).min(hgt);
        if IsZoomed(h).as_bool() || IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        let _ = SetWindowPos(
            h,
            None,
            r.left + x.min(w - largeur),
            r.top + y.min(hgt - hauteur),
            largeur,
            hauteur,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
    true
}
