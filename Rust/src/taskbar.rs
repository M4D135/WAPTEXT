//! Icône de la barre des tâches : avancement et clignotement.
//! La page annonce un état, la fenêtre décide ici de ce que Windows montre.
//! Aucun texte de la page ne sort : seulement un état connu et deux nombres.
use std::time::{Duration, Instant};

/// Plusieurs fins rapprochées ne font clignoter l’icône qu’une fois.
const GROUP: Duration = Duration::from_secs(1);
/// Un parc entier tient largement sous cette borne.
const MOST: u64 = 1_000_000;

/// Interrupteurs des réglages, chacun sur son bit.
const PROGRESS: u8 = 1;
const READS: u8 = 2;
const SENDS: u8 = 4;
const THRESHOLDS: u8 = 8;
const SWITCHES: [(&str, u8); 4] = [
    ("taskProgress", PROGRESS),
    ("taskReads", READS),
    ("taskSends", SENDS),
    ("taskThresholds", THRESHOLDS),
];

/// Le contrôleur recopie ici les interrupteurs après chaque demande. La fenêtre
/// vit sur un autre fil. Tant qu’il n’a rien dit, l’icône ne bouge pas.
pub(crate) fn allow(off: impl Fn(&str) -> bool) {
    set(SWITCHES
        .iter()
        .filter(|(name, _)| !off(name))
        .fold(0, |bits, (_, bit)| bits | bit));
}
#[cfg(not(test))]
static ALLOWED: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
#[cfg(not(test))]
fn set(bits: u8) {
    ALLOWED.store(bits, std::sync::atomic::Ordering::Relaxed);
}
#[cfg(not(test))]
fn allowed() -> u8 {
    ALLOWED.load(std::sync::atomic::Ordering::Relaxed)
}
// Chaque essai a son fil, donc ses propres interrupteurs.
#[cfg(test)]
thread_local! { static ALLOWED: std::cell::Cell<u8> = const { std::cell::Cell::new(0) }; }
#[cfg(test)]
fn set(bits: u8) {
    ALLOWED.set(bits);
}
#[cfg(test)]
pub(crate) fn allowed() -> u8 {
    ALLOWED.get()
}

/// Ce que l’icône montre.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Show {
    #[default]
    Nothing,
    Busy,
    Part(u64, u64),
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Message {
    Show(Show),
    /// Une fin, et l’interrupteur qui autorise son clignotement.
    End {
        ok: bool,
        switch: u8,
    },
}

/// `None` : la demande n’est pas pour l’icône et suit son chemin habituel.
/// `Some(None)` : elle l’est, mais elle est mal formée et reste sans effet.
fn read(raw: &str) -> Option<Option<Message>> {
    // Les autres demandes peuvent porter des milliers de postes : elles ne sont
    // pas analysées deux fois.
    if !raw.contains("\"Taskbar\"") {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(raw).ok()?;
    if v["action"] != "Taskbar" {
        return None;
    }
    Some(message(&v))
}

fn message(v: &serde_json::Value) -> Option<Message> {
    let end = |ok| {
        let switch = match v.get("event").map(|e| e.as_str()) {
            None | Some(Some("read")) => READS,
            Some(Some("send")) => SENDS,
            Some(Some("threshold")) => THRESHOLDS,
            _ => return None,
        };
        Some(Message::End { ok, switch })
    };
    Some(match v["state"].as_str()? {
        "none" => Message::Show(Show::Nothing),
        "indeterminate" => Message::Show(Show::Busy),
        "progress" => {
            let total = v["total"].as_u64().filter(|n| (1..=MOST).contains(n))?;
            Message::Show(Show::Part(v["value"].as_u64()?.min(total), total))
        }
        "done" => return end(true),
        "error" => return end(false),
        _ => return None,
    })
}

/// Ce que Windows doit faire maintenant.
#[derive(Debug, Default, PartialEq, Eq)]
struct Step {
    show: Option<Show>,
    flash: bool,
}

#[derive(Default)]
struct Bar {
    wanted: Show,
    shown: Show,
    flash: Option<Instant>,
}

impl Bar {
    fn receive(&mut self, message: Message, allowed: u8, now: Instant) {
        match message {
            Message::Show(show) => self.wanted = show,
            Message::End { ok, switch } => {
                // Un seuil franchi n’interrompt pas l’avancement affiché.
                if switch != THRESHOLDS {
                    self.wanted = if ok { Show::Nothing } else { Show::Failed };
                }
                if allowed & switch != 0 {
                    self.flash.get_or_insert(now + GROUP);
                }
            }
        }
    }
    /// `front` n’est lu que s’il reste quelque chose à signaler.
    fn tick(&mut self, allowed: u8, now: Instant, front: impl FnOnce() -> bool) -> Step {
        if (self.flash.is_some() || self.wanted == Show::Failed) && front() {
            // L’écran est sous les yeux de l’utilisateur : il a déjà le résultat.
            self.flash = None;
            if self.wanted == Show::Failed {
                self.wanted = Show::Nothing;
            }
        }
        let flash = self.flash.is_some_and(|due| now >= due);
        if flash {
            self.flash = None;
        }
        let show = if allowed & PROGRESS == 0 {
            Show::Nothing
        } else {
            self.wanted
        };
        let changed = show != self.shown;
        self.shown = show;
        Step {
            show: changed.then_some(show),
            flash,
        }
    }
}

#[cfg(windows)]
pub(crate) use bureau::Taskbar;
#[cfg(windows)]
mod bureau {
    use super::{allowed, read, Bar, Show};
    use std::time::Instant;
    use windows::Win32::{
        Foundation::HWND,
        System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
        UI::{Shell::*, WindowsAndMessaging::*},
    };

    /// À garder sur le fil de la fenêtre et à libérer avant `CoUninitialize`.
    #[derive(Default)]
    pub(crate) struct Taskbar {
        bar: Bar,
        list: Option<ITaskbarList3>,
        tried: bool,
    }

    impl Taskbar {
        /// Vrai si la demande était pour l’icône : le contrôleur ne la voit pas.
        pub(crate) fn receive(&mut self, request: &str) -> bool {
            let Some(message) = read(request) else {
                return false;
            };
            if let Some(message) = message {
                self.bar.receive(message, allowed(), Instant::now());
            }
            true
        }
        pub(crate) fn tick(&mut self, hwnd: HWND) {
            let step = self.bar.tick(allowed(), Instant::now(), || front(hwnd));
            if let Some(show) = step.show {
                self.draw(hwnd, show);
            }
            if step.flash {
                flash(hwnd);
            }
        }
        // Un poste sans barre des tâches garde le clignotement et l’écran : rien
        // ici ne peut arrêter la console.
        fn draw(&mut self, hwnd: HWND, show: Show) {
            unsafe {
                if !self.tried {
                    self.tried = true;
                    self.list =
                        CoCreateInstance::<_, ITaskbarList3>(&TaskbarList, None, CLSCTX_INPROC_SERVER)
                            .and_then(|list| list.HrInit().map(|_| list))
                            .ok();
                }
                let Some(list) = &self.list else { return };
                let (state, value) = match show {
                    Show::Nothing => (TBPF_NOPROGRESS, None),
                    Show::Busy => (TBPF_INDETERMINATE, None),
                    Show::Part(value, total) => (TBPF_NORMAL, Some((value, total))),
                    Show::Failed => (TBPF_ERROR, Some((1, 1))),
                };
                let _ = list.SetProgressState(hwnd, state);
                if let Some((value, total)) = value {
                    let _ = list.SetProgressValue(hwnd, value, total);
                }
            }
        }
    }

    /// Une question ou un choix de fichier ouvert par WAPTEXT compte comme sa fenêtre.
    fn front(hwnd: HWND) -> bool {
        unsafe {
            let top = GetForegroundWindow();
            !IsIconic(hwnd).as_bool()
                && !top.is_invalid()
                && (top == hwnd || GetAncestor(top, GA_ROOTOWNER) == hwnd)
        }
    }

    /// L’icône seule change. La fenêtre ne passe jamais devant une autre.
    fn flash(hwnd: HWND) {
        let info = FLASHWINFO {
            cbSize: std::mem::size_of::<FLASHWINFO>() as u32,
            hwnd,
            dwFlags: FLASHW_TRAY,
            uCount: 1,
            dwTimeout: 0,
        };
        unsafe {
            let _ = FlashWindowEx(&info);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: u8 = PROGRESS | READS | SENDS | THRESHOLDS;

    fn text(raw: &str) -> Message {
        read(raw).flatten().unwrap_or_else(|| panic!("{raw}"))
    }
    fn end(ok: bool, switch: u8) -> Message {
        Message::End { ok, switch }
    }

    #[test]
    fn seuls_les_messages_de_l_icone_quittent_le_chemin_du_controleur() {
        for other in [
            r#"{"action":"Api","op":"hosts"}"#,
            r#"{"action":"Copy","text":"\"Taskbar\""}"#,
            r#"{"action":"Copy","text":"Taskbar","from":"Taskbar"}"#,
            r#"{"action":["Taskbar"],"state":"done"}"#,
            r#"["Taskbar"]"#,
            r#"{"action":"Taskbar""#,
            "",
        ] {
            assert_eq!(read(other), None, "{other}");
        }
        assert_eq!(
            text(r#"{"action":"Taskbar","state":"progress","value":3,"total":24}"#),
            Message::Show(Show::Part(3, 24))
        );
        assert_eq!(
            text(r#"{"action":"Taskbar","state":"none"}"#),
            Message::Show(Show::Nothing)
        );
        assert_eq!(
            text(r#"{"action":"Taskbar","state":"indeterminate"}"#),
            Message::Show(Show::Busy)
        );
        for (event, switch) in [
            ("", READS),
            (r#","event":"read""#, READS),
            (r#","event":"send""#, SENDS),
            (r#","event":"threshold""#, THRESHOLDS),
        ] {
            for (state, ok) in [("done", true), ("error", false)] {
                let raw = format!(r#"{{"action":"Taskbar","state":"{state}"{event}}}"#);
                assert_eq!(text(&raw), end(ok, switch), "{raw}");
            }
        }
    }

    #[test]
    fn les_valeurs_sont_bornees_et_un_message_incorrect_reste_sans_effet() {
        assert_eq!(
            text(r#"{"action":"Taskbar","state":"progress","value":900,"total":24}"#),
            Message::Show(Show::Part(24, 24))
        );
        for wrong in [
            r#""state":"progress""#,
            r#""state":"progress","value":1"#,
            r#""state":"progress","value":1,"total":0"#,
            r#""state":"progress","value":-1,"total":5"#,
            r#""state":"progress","value":0.5,"total":5"#,
            r#""state":"progress","value":"1","total":5"#,
            r#""state":"progress","value":1,"total":1000001"#,
            r#""state":"progress","value":1,"total":99999999999999999999999"#,
            r#""state":"paused""#,
            r#""state":7"#,
            r#""state":"done","event":"POSTE-DEMO""#,
            r#""state":"done","event":7"#,
            r#""value":1"#,
        ] {
            let raw = format!(r#"{{"action":"Taskbar",{wrong}}}"#);
            assert_eq!(read(&raw), Some(None), "{raw}");
        }
    }

    #[test]
    fn les_fins_rapprochees_clignotent_une_fois_et_seulement_derriere() {
        let (start, mut bar) = (Instant::now(), Bar::default());
        let at = |ms| start + Duration::from_millis(ms);
        // Trois fins en moins d’une seconde, fenêtre derrière une autre.
        bar.receive(end(true, READS), ALL, at(0));
        bar.receive(end(false, SENDS), ALL, at(300));
        assert!(!bar.tick(ALL, at(350), || false).flash);
        bar.receive(end(true, THRESHOLDS), ALL, at(900));
        assert!(bar.tick(ALL, at(1_000), || false).flash);
        for ms in [1_050, 1_900, 5_000] {
            assert!(!bar.tick(ALL, at(ms), || false).flash, "{ms}");
        }
        // Un nouvel événement a droit à son propre clignotement.
        bar.receive(end(true, READS), ALL, at(6_000));
        assert!(bar.tick(ALL, at(7_000), || false).flash);
        // Devant, ou revenue devant avant l’échéance : rien.
        bar.receive(end(true, READS), ALL, at(8_000));
        assert!(!bar.tick(ALL, at(8_050), || true).flash);
        assert!(!bar.tick(ALL, at(9_500), || false).flash);
    }

    #[test]
    fn une_erreur_reste_rouge_jusqu_au_retour_devant() {
        let (now, mut bar) = (Instant::now(), Bar::default());
        let show = |bar: &mut Bar, front| bar.tick(ALL, now, || front).show;
        bar.receive(Message::Show(Show::Part(2, 8)), ALL, now);
        assert_eq!(show(&mut bar, false), Some(Show::Part(2, 8)));
        assert_eq!(show(&mut bar, false), None, "Même état, aucun appel à Windows");
        bar.receive(end(false, SENDS), ALL, now);
        assert_eq!(show(&mut bar, false), Some(Show::Failed));
        assert_eq!(show(&mut bar, false), None);
        assert_eq!(show(&mut bar, true), Some(Show::Nothing));
        // Une fin réussie efface l’avancement. Un seuil ne le touche pas.
        bar.receive(Message::Show(Show::Busy), ALL, now);
        bar.receive(end(true, THRESHOLDS), ALL, now);
        assert_eq!(show(&mut bar, false), Some(Show::Busy));
        bar.receive(end(true, READS), ALL, now);
        assert_eq!(show(&mut bar, false), Some(Show::Nothing));
    }

    #[test]
    fn chaque_interrupteur_ne_coupe_que_sa_part() {
        let now = Instant::now();
        for (name, bit) in SWITCHES {
            allow(|key| key == name);
            assert_eq!(allowed(), ALL & !bit, "{name}");
            for switch in [READS, SENDS, THRESHOLDS] {
                let mut bar = Bar::default();
                bar.receive(end(true, switch), allowed(), now);
                assert_eq!(
                    bar.tick(allowed(), now + GROUP, || false).flash,
                    switch != bit,
                    "{name} {switch}"
                );
            }
            let mut bar = Bar::default();
            bar.receive(Message::Show(Show::Busy), allowed(), now);
            let shown = bar.tick(allowed(), now, || false).show;
            assert_eq!(shown, (bit != PROGRESS).then_some(Show::Busy), "{name}");
        }
        allow(|_| true);
        assert_eq!(allowed(), 0);
        // Couper la progression pendant une lecture efface ce qui est affiché.
        let mut bar = Bar::default();
        bar.receive(Message::Show(Show::Busy), ALL, now);
        assert_eq!(bar.tick(ALL, now, || false).show, Some(Show::Busy));
        assert_eq!(bar.tick(ALL & !PROGRESS, now, || false).show, Some(Show::Nothing));
    }

    #[test]
    fn la_fenetre_n_est_interrogee_que_si_un_signal_attend() {
        let (now, mut bar) = (Instant::now(), Bar::default());
        let quiet = || -> bool { panic!("lecture inutile") };
        assert_eq!(bar.tick(ALL, now, quiet), Step::default());
        bar.receive(Message::Show(Show::Busy), ALL, now);
        assert_eq!(bar.tick(ALL, now, quiet).show, Some(Show::Busy));
    }
}
