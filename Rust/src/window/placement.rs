//! Chaque cadre Windows garde le comportement de sa barre de titre.
//! Le menu système (Alt+Espace) place uniquement le cadre que l'on manipule.
use super::*;
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, MonitorFromWindow, HDC, HMONITOR, MONITORINFO,
    MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
};

const BASE: usize = 0x5800;
const ECRANS: usize = 0x6000;
const FIN: usize = 0xf000; // Réservé par Windows à partir de SC_SIZE.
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
    static CHOIX: RefCell<Option<(HWND, Vec<Ecran>)>> = const { RefCell::new(None) };
}

#[derive(Clone, Copy, PartialEq)]
struct Ecran {
    id: HMONITOR,
    zone: RECT,
    surface: RECT,
    principal: bool,
    nom: [u16; 32],
}

fn moniteurs() -> Vec<Ecran> {
    unsafe extern "system" fn noter(
        id: HMONITOR,
        _: HDC,
        _: *mut RECT,
        data: LPARAM,
    ) -> windows::core::BOOL {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(id, &mut info.monitorInfo).as_bool() {
            let liste = &mut *(data.0 as *mut Vec<Ecran>);
            liste.push(Ecran {
                id,
                zone: info.monitorInfo.rcWork,
                surface: info.monitorInfo.rcMonitor,
                principal: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
                nom: info.szDevice,
            });
        }
        true.into()
    }
    let mut liste: Vec<Ecran> = Vec::new();
    let data = LPARAM((&mut liste as *mut Vec<Ecran>) as isize);
    if !unsafe { EnumDisplayMonitors(None, None, Some(noter), data) }.as_bool() {
        return Vec::new();
    }
    liste.sort_by_key(|e| e.nom);
    liste
}

// Le menu est reconstruit à l'ouverture, y compris après branchement à chaud.
pub(super) fn preparer(h: HWND, wp: WPARAM) {
    unsafe {
        let menu = HMENU(wp.0 as _);
        if GetMenuItemID(menu, 0) != ECRANS as u32 {
            return;
        }
        CHOIX.take();
        while GetMenuItemCount(Some(menu)) > 0 {
            if DeleteMenu(menu, 0, MF_BYPOSITION).is_err() {
                return;
            }
        }
        let liste = moniteurs();
        let ici = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        for (i, e) in liste.iter().take((FIN - ECRANS) / 16).enumerate() {
            let r = e.zone;
            let nom = String::from_utf16_lossy(&e.nom);
            let numero = nom
                .trim_end_matches('\0')
                .trim_start_matches(r"\\.\DISPLAY");
            let numero = numero.parse::<usize>().unwrap_or(i + 1);
            let suffixe = if e.principal { " · principal" } else { "" };
            let texte = format!(
                "Écran {numero} · {} × {}{suffixe}",
                r.right - r.left,
                r.bottom - r.top
            );
            let flags = if e.id == ici { MF_CHECKED } else { MF_STRING };
            let _ = AppendMenuW(menu, flags, ECRANS + 16 * i, &HSTRING::from(texte));
        }
        if liste.is_empty() {
            let _ = AppendMenuW(menu, MF_GRAYED, ECRANS, w!("Aucun écran disponible"));
        }
        CHOIX.replace(Some((h, liste)));
    }
}

fn transferer(h: HWND, index: usize) -> Option<()> {
    let (source, liste) = CHOIX.take()?;
    let dest = liste.get(index)?;
    // Ne jamais réinterpréter un indice si la topologie a changé entre-temps.
    if source != h || liste != moniteurs() {
        return None;
    }
    unsafe {
        let ici = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        if ici == dest.id {
            return Some(());
        }
        let a = liste.iter().find(|e| e.id == ici)?.zone;
        let b = dest.zone;
        let mut r = RECT::default();
        let plein = IsZoomed(h).as_bool();
        if plein || IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        let resultat = (|| {
            GetWindowRect(h, &mut r).ok()?;
            let main = CADRES.get()[0] == Some(h);
            let (x, w) = crate::ecrans::axe(
                (r.left, r.right),
                (a.left, a.right),
                (b.left, b.right),
                if main { 780 } else { 280 },
            )?;
            let (y, t) = crate::ecrans::axe(
                (r.top, r.bottom),
                (a.top, a.bottom),
                (b.top, b.bottom),
                if main { 510 } else { 180 },
            )?;
            SetWindowPos(h, None, x, y, w, t, SWP_NOZORDER | SWP_NOACTIVATE).ok()
        })();
        if plein {
            let _ = ShowWindow(h, SW_MAXIMIZE);
        }
        resultat
    }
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
        res?;
        let ecrans = CreatePopupMenu()?;
        let res = AppendMenuW(ecrans, MF_GRAYED, ECRANS, w!("Écrans")).and_then(|_| {
            AppendMenuW(
                menu,
                MF_POPUP,
                ecrans.0 as usize,
                w!("Déplacer vers un écran"),
            )
        });
        if res.is_err() {
            let _ = DestroyMenu(ecrans);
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
    if (ECRANS..FIN).contains(&wp.0) {
        let _ = transferer(h, (wp.0 - ECRANS) / 16);
        return true;
    }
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

use crate::ecrans::{Position, Zone};
fn zone(r: RECT) -> Zone {
    [r.left, r.top, r.right, r.bottom]
}
impl Ecran {
    fn numero(&self) -> u32 {
        String::from_utf16_lossy(&self.nom)
            .trim_end_matches('\0')
            .strip_prefix(r"\\.\DISPLAY")
            .and_then(|n| n.parse().ok())
            .unwrap_or_default()
    }
}
pub(super) fn position(h: HWND) -> Option<Position> {
    unsafe {
        let id = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        let e = moniteurs().into_iter().find(|e| e.id == id)?;
        let mut agrandi = IsZoomed(h).as_bool();
        let cadre = if agrandi || IsIconic(h).as_bool() {
            let mut wp = WINDOWPLACEMENT {
                length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
                ..Default::default()
            };
            GetWindowPlacement(h, &mut wp).ok()?;
            agrandi |= wp.flags.contains(WPF_RESTORETOMAXIMIZED);
            // rcNormalPosition est relatif à l'aire de travail (barre en haut ou à gauche).
            let r = wp.rcNormalPosition;
            let x = e.zone.left - e.surface.left;
            let y = e.zone.top - e.surface.top;
            [r.left + x, r.top + y, r.right + x, r.bottom + y]
        } else {
            let mut r = RECT::default();
            GetWindowRect(h, &mut r).ok()?;
            zone(r)
        };
        Some(Position {
            ecran: e.numero(),
            zone: zone(e.zone),
            cadre,
            agrandi,
        })
    }
}
pub(super) fn reprendre(h: HWND, p: &Position, principal: bool) -> Option<()> {
    let zones = moniteurs()
        .iter()
        .map(|e| (e.numero(), zone(e.zone), e.principal))
        .collect::<Vec<_>>();
    let [x, y, r, b] = p.cible(&zones, principal)?;
    unsafe {
        // Un changement de DPI peut suggérer une autre taille pendant le premier passage.
        for _ in 0..2 {
            SetWindowPos(h, None, x, y, r - x, b - y, SWP_NOZORDER | SWP_NOACTIVATE).ok()?;
            let mut obtenu = RECT::default();
            if GetWindowRect(h, &mut obtenu).is_ok() && zone(obtenu) == [x, y, r, b] {
                break;
            }
        }
    }
    Some(())
}
