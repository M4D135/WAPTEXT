//! Sessions ouvertes sur un poste : lecture, court message, fermeture d’une seule session.
//! Toute demande relit la session d’abord : même numéro, même personne, même heure d’ouverture.
use super::*;

const GONE: &str = "Cette session est fermée ou a changé. Relisez les sessions. Rien n’a été envoyé.";
const UNSURE: &str = "Le poste ne donne pas l’heure d’ouverture de cette session. Sans elle, une session remplacée ne se voit pas. Rien n’a été envoyé.";
const TEXT: &str = "Écrivez un message de 1 à 240 caractères, sur une ou plusieurs lignes.";
pub(super) const TITLE: &str = "Message du service informatique";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum State {
    Active,
    Connected,
    Disconnected,
    Other,
}
#[derive(Clone, Debug)]
pub(super) struct Session {
    pub(super) id: u32,
    pub(super) state: State,
    pub(super) user: String,
    /// Nom de station : « Console », « RDP-Tcp#3 », vide pour une session déconnectée.
    pub(super) station: String,
    /// Heure d’ouverture brute, telle que Windows la rend. Elle identifie la session.
    pub(super) logon: i64,
    /// Âges en secondes mesurés par l’horloge du poste, donc justes même si elle dérive.
    pub(super) opened: Option<i64>,
    pub(super) idle: Option<i64>,
    pub(super) left: Option<i64>,
}
pub(super) trait Desk {
    fn list(&self) -> Res<Vec<Session>>;
    /// Seulement les personnes connectées, quand le poste refuse le détail.
    fn people(&self) -> Res<Vec<String>>;
    fn tell(&self, id: u32, text: &str) -> Res<()>;
    fn close(&self, id: u32) -> Res<()>;
}

fn key(s: &Session) -> Value {
    json!({"id":s.id,"user":s.user,"logon":s.logon.to_string()})
}
fn shown(s: &Session) -> Value {
    let minutes = |v: Option<i64>| v.filter(|n| *n >= 0).map(|n| n / 60);
    let station = s.station.to_ascii_lowercase();
    json!({"key":key(s),"id":s.id,"user":safe(&s.user),
        "place":if station=="console"{"Écran du poste"}else if station.starts_with("rdp"){"Bureau à distance"}else{"Emplacement non fourni"},
        "state":match s.state {State::Active=>"Active",State::Connected=>"Connectée",State::Disconnected=>"Déconnectée",State::Other=>"Autre état"},
        "disconnected":s.state==State::Disconnected,
        // La page grise les deux gestes avec cette raison. La demande est refusée aussi.
        "why":if s.logon>0{""}else{UNSURE.trim_end_matches(" Rien n’a été envoyé.")},
        "opened":minutes(s.opened),"idle":minutes(s.idle),"left":minutes(s.left)})
}
/// « DOMAINE\ » sans nom derrière ne désigne personne.
fn named(user: &str) -> bool {
    user.rsplit('\\').next().is_some_and(|name| !name.trim().is_empty())
}
/// Les sessions techniques n’ont pas de personne : elles ne se ferment pas d’ici.
fn people(desk: &dyn Desk) -> Res<Vec<Session>> {
    let mut list = desk.list()?;
    list.retain(|s| named(&s.user));
    list.sort_by_key(|s| (s.state != State::Active, s.state == State::Disconnected, s.id));
    Ok(list)
}

pub(super) fn read(desk: &dyn Desk) -> Res<Value> {
    match people(desk) {
        Ok(list) => Ok(json!({"detail":true,"at":stamp(OffsetDateTime::now_utc()),"sessions":list.iter().map(shown).collect::<Vec<_>>()})),
        Err(refused) => {
            let mut names = desk.people().map_err(|_| refused.clone())?;
            // Un compte d’ordinateur finit par « $ ». Une personne y figure une fois par ouverture.
            names.retain(|n| !n.ends_with('$') && named(n));
            names.sort_by_key(|n| n.to_lowercase());
            names.dedup_by_key(|n| n.to_lowercase());
            Ok(json!({"detail":false,
                "warning":format!("{refused} Seules les personnes vues par Windows sont affichées, sans état ni ancienneté."),
                "at":stamp(OffsetDateTime::now_utc()),
                "sessions":names.iter().map(|n|json!({"user":safe(n)})).collect::<Vec<_>>()}))
        }
    }
}
fn find(desk: &dyn Desk, wanted: &Value) -> Res<Session> {
    let found = people(desk)?.into_iter().find(|s| key(s) == *wanted).ok_or(GONE)?;
    // 0 : heure non fournie. Une autre session de la même personne aurait la même clé.
    if found.logon <= 0 {
        return Err(UNSURE.into());
    }
    Ok(found)
}
pub(super) fn message(text: &str) -> Res<String> {
    let text = text.replace("\r\n", "\n");
    let text = text.trim();
    let bad = |c: char| c.is_control() && c != '\n' || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}');
    if text.is_empty() || text.chars().count() > 240 || text.contains(bad) {
        return Err(TEXT.into());
    }
    Ok(text.replace('\n', "\r\n"))
}

/// Question posée avant l’envoi. La session est nommée comme dans l’aperçu, puis relue.
pub(super) fn order(v: &Value, name: &str, request: &mut Value) -> Res<String> {
    let key = &v["key"];
    let (user, logon) = (key["user"].as_str().unwrap_or(""), key["logon"].as_str().unwrap_or(""));
    let id = key["id"].as_u64().and_then(|n| u32::try_from(n).ok());
    let plain = named(user) && user.chars().count() <= 260 && !user.chars().any(char::is_control);
    let opened = logon.parse::<i64>().ok().filter(|n| n.to_string() == logon);
    let (Some(id), Some(opened)) = (id.filter(|_| plain), opened) else {
        return Err("Session non identifiable. Relisez les sessions. Rien n’a été envoyé.".into());
    };
    if opened <= 0 {
        return Err(UNSURE.into());
    }
    request["key"] = json!({"id":id,"user":user,"logon":logon});
    let user = safe(user);
    if request["action"] == "CloseSession" {
        return Ok(format!("Fermer la session de {user} sur {name} ? Un travail non enregistré sera perdu."));
    }
    let text = message(v["text"].as_str().unwrap_or(""))?;
    request["text"] = json!(text);
    let line: Vec<_> = text.split_whitespace().collect();
    Ok(format!("Envoyer ce message à {user} sur {name} ? « {} »", line.join(" ")))
}
/// Rappel ajouté à la question d’un redémarrage : qui serait coupé, d’après la dernière lecture.
/// Une lecture de repli nomme des personnes vues par Windows, sans prouver qu’une session est ouverte.
pub(crate) fn reminder(read: &Value) -> Option<String> {
    let (at, list) = (read["at"].as_str()?, read["sessions"].as_array()?);
    let simple = read["detail"] == false;
    if list.is_empty() {
        return Some(if simple {
            format!("Aucune personne vue par Windows le {at}, mais le poste a refusé le détail des sessions.")
        } else {
            format!("Aucune session ouverte à la lecture du {at}.")
        });
    }
    let mut names: Vec<_> = list
        .iter()
        .take(5)
        .map(|s| match s["state"].as_str() {
            Some(state) => format!("{} ({})", s["user"].as_str().unwrap_or(DASH), state.to_lowercase()),
            None => s["user"].as_str().unwrap_or(DASH).to_owned(),
        })
        .collect();
    match list.len() - names.len() {
        0 => {}
        1 => names.push("1 autre".into()),
        n => names.push(format!("{n} autres")),
    }
    let names = names.join(", ");
    Some(if simple {
        format!("Personnes vues par Windows le {at}, sans le détail des sessions : {names}.")
    } else {
        format!("Sessions lues le {at}, qui seront fermées : {names}.")
    })
}

pub(super) fn tell(desk: &dyn Desk, wanted: &Value, text: &str, stop: Stop<'_>) -> Res<Value> {
    let text = message(text)?;
    let session = find(desk, wanted)?;
    check(stop)?;
    desk.tell(session.id, &text)?;
    Ok(json!({"message":format!("Message transmis à la session de {}. La lecture par la personne n’est pas confirmée.",safe(&session.user))}))
}
pub(super) fn close(desk: &dyn Desk, wanted: &Value, stop: Stop<'_>, wait: Duration) -> Res<Value> {
    let session = find(desk, wanted)?;
    let user = safe(&session.user);
    check(stop)?;
    desk.close(session.id)?;
    let mut open = None;
    for i in 0..20 {
        if i > 0 {
            std::thread::sleep(wait);
        }
        // Une relecture refusée ne prouve pas la fermeture : on continue jusqu’au délai.
        open = people(desk).ok().map(|l| l.iter().any(|s| key(s) == *wanted));
        if open == Some(false) {
            return Ok(json!({"message":format!("Session de {user} fermée. Fermeture confirmée par le poste.")}));
        }
    }
    Err(if open.is_some() {
        format!("Fermeture demandée, session de {user} encore visible. Une application peut la retenir. Relisez les sessions avant toute nouvelle demande.")
    } else {
        format!("Fermeture demandée pour {user}. Le poste n’a pas répondu ensuite, le résultat n’est pas connu. Relisez les sessions avant toute nouvelle demande.")
    })
}

#[cfg(windows)]
pub(super) mod native {
    use super::*;
    use windows::{
        core::{HSTRING, PWSTR},
        Win32::{
            Foundation::HANDLE,
            NetworkManagement::NetManagement::{
                NetApiBufferFree, NetWkstaUserEnum, MAX_PREFERRED_LENGTH, WKSTA_USER_INFO_1,
            },
            System::RemoteDesktop::*,
            UI::WindowsAndMessaging::{MB_ICONINFORMATION, MB_OK, MESSAGEBOX_RESULT},
        },
    };

    struct Memory(PWSTR);
    impl Drop for Memory {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { WTSFreeMemory(self.0 .0.cast()) }
            }
        }
    }
    /// Un refus nommé par Windows ne laisse rien derrière lui. Les autres codes gardent le doute.
    fn unsent(e: windows::core::Error) -> String {
        if matches!(e.code().0 as u32 & 0xffff, 2 | 5 | 53 | 1326 | 1722 | 1723 | 7022) {
            crate::effects::refused();
        }
        failure(e)
    }
    fn failure(e: windows::core::Error) -> String {
        let code = e.code().0 as u32 & 0xffff;
        let detail = match code {
            5 => "Le poste refuse ce geste à distance. C’est le réglage habituel de Windows sur un poste client.",
            2 | 7022 => "Session introuvable sur ce poste.",
            53 | 1722 | 1723 => "Poste injoignable pour la gestion des sessions. Vérifiez le réseau et le pare-feu.",
            1326 => "Authentification Windows refusée. Vérifiez le compte dans Comptes.",
            _ => "Gestion des sessions impossible.",
        };
        format!("{detail} ({code})")
    }

    pub(in super::super) struct Remote {
        server: HANDLE,
        /// Nom vide : le poste du technicien.
        host: HSTRING,
        local: bool,
    }
    impl Remote {
        pub(in super::super) fn open(name: &str) -> Self {
            let host = HSTRING::from(name);
            let local = name.is_empty();
            let server = if local {
                WTS_CURRENT_SERVER_HANDLE
            } else {
                unsafe { WTSOpenServerExW(&host) }
            };
            Self { server, host, local }
        }
        fn detail(&self, id: u32) -> Option<WTSINFOW> {
            let mut raw = PWSTR::null();
            let mut size = 0;
            unsafe {
                WTSQuerySessionInformationW(Some(self.server), id, WTSSessionInfo, &mut raw, &mut size)
            }
            .ok()?;
            let memory = Memory(raw);
            // La taille rendue est contrôlée avant toute lecture du tampon.
            (size as usize >= std::mem::size_of::<WTSINFOW>() && !raw.is_null())
                .then(|| unsafe { memory.0 .0.cast::<WTSINFOW>().read_unaligned() })
        }
    }
    impl Drop for Remote {
        fn drop(&mut self) {
            if !self.local {
                unsafe { WTSCloseServer(self.server) }
            }
        }
    }
    fn text(raw: PWSTR) -> String {
        if raw.is_null() {
            return String::new();
        }
        unsafe { raw.to_string() }.unwrap_or_default()
    }
    impl Desk for Remote {
        fn list(&self) -> Res<Vec<Session>> {
            let mut level = 1;
            let mut raw = std::ptr::null_mut();
            let mut count = 0;
            unsafe { WTSEnumerateSessionsExW(Some(self.server), &mut level, 0, &mut raw, &mut count) }
                .map_err(failure)?;
            if raw.is_null() {
                return Err("Liste des sessions absente.".into());
            }
            let rows = unsafe { std::slice::from_raw_parts(raw, count as usize) };
            let list = rows
                .iter()
                .map(|row| {
                    let (domain, user) = (text(row.pDomainName), text(row.pUserName));
                    let info = self.detail(row.SessionId);
                    // Durées calculées entre deux heures du même poste, en dixièmes de microseconde.
                    let age = |pick: fn(&WTSINFOW) -> i64| {
                        info.as_ref()
                            .filter(|i| pick(i) > 0 && i.CurrentTime >= pick(i))
                            .map(|i| (i.CurrentTime - pick(i)) / 10_000_000)
                    };
                    Session {
                        id: row.SessionId,
                        state: match row.State {
                            WTSActive => State::Active,
                            WTSConnected => State::Connected,
                            WTSDisconnected => State::Disconnected,
                            _ => State::Other,
                        },
                        user: if user.is_empty() { user } else { format!("{domain}\\{user}") },
                        station: text(row.pSessionName),
                        logon: info.as_ref().map_or(0, |i| i.LogonTime),
                        opened: age(|i| i.LogonTime),
                        idle: age(|i| i.LastInputTime),
                        left: if row.State == WTSDisconnected { age(|i| i.DisconnectTime) } else { None },
                    }
                })
                .collect();
            unsafe {
                let _ = WTSFreeMemoryExW(WTSTypeSessionInfoLevel1, raw.cast(), count);
            }
            Ok(list)
        }
        fn people(&self) -> Res<Vec<String>> {
            let mut raw = std::ptr::null_mut();
            let (mut read, mut total) = (0, 0);
            let code = unsafe {
                NetWkstaUserEnum(&self.host, 1, Some(&mut raw), MAX_PREFERRED_LENGTH, Some(&mut read), &mut total, None)
            };
            if code != 0 || raw.is_null() {
                return Err(format!("Personnes connectées non lues ({code})."));
            }
            let rows = unsafe { std::slice::from_raw_parts(raw.cast::<WKSTA_USER_INFO_1>(), read as usize) };
            let names = rows
                .iter()
                .map(|r| format!("{}\\{}", text(r.wkui1_logon_domain), text(r.wkui1_username)))
                .collect();
            unsafe {
                let _ = NetApiBufferFree(Some(raw.cast()));
            }
            Ok(names)
        }
        fn tell(&self, id: u32, message: &str) -> Res<()> {
            let (title, message) = (HSTRING::from(TITLE), HSTRING::from(message));
            let size = |s: &HSTRING| (s.len() * 2) as u32;
            let mut reply = MESSAGEBOX_RESULT::default();
            crate::effects::sending();
            unsafe {
                WTSSendMessageW(Some(self.server), id, &title, size(&title), &message, size(&message), MB_OK | MB_ICONINFORMATION, 0, &mut reply, false)
            }
            .map_err(unsent)
        }
        fn close(&self, id: u32) -> Res<()> {
            crate::effects::sending();
            unsafe { WTSLogoffSession(Some(self.server), id, false) }.map_err(unsent)
        }
    }

    #[test]
    fn le_poste_local_rend_une_liste_lisible() {
        // Poste de compilation : la liste peut être vide, la lecture ne doit ni échouer ni paniquer.
        let desk = Remote::open("");
        let out = read(&desk).unwrap();
        assert!(out["sessions"].is_array());
        assert!(desk.people().is_ok());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    fn session(id: u32, state: State, user: &str, station: &str) -> Session {
        Session { id, state, user: user.into(), station: station.into(), logon: 1000 + i64::from(id), opened: Some(7200), idle: Some(59), left: None }
    }
    struct Fake {
        list: Res<Vec<Session>>,
        people: Res<Vec<String>>,
        sent: RefCell<Vec<String>>,
        /// Relectures avant que la fermeture se voie.
        linger: Cell<usize>,
        /// Le poste ne répond plus après la demande.
        lost: Cell<bool>,
    }
    fn fake(list: Vec<Session>) -> Fake {
        Fake { list: Ok(list), people: Err("refus simple".into()), sent: RefCell::default(), linger: Cell::new(0), lost: Cell::new(false) }
    }
    impl Desk for Fake {
        fn list(&self) -> Res<Vec<Session>> {
            let mut list = self.list.clone()?;
            if self.lost.get() && !self.sent.borrow().is_empty() {
                return Err("Poste injoignable.".into());
            }
            for sent in self.sent.borrow().iter().filter_map(|s| s.strip_prefix("close ")) {
                if self.linger.get() > 0 {
                    self.linger.set(self.linger.get() - 1);
                } else {
                    list.retain(|s| s.id.to_string() != sent);
                }
            }
            Ok(list)
        }
        fn people(&self) -> Res<Vec<String>> {
            self.people.clone()
        }
        fn tell(&self, id: u32, text: &str) -> Res<()> {
            self.sent.borrow_mut().push(format!("tell {id} {text}"));
            Ok(())
        }
        fn close(&self, id: u32) -> Res<()> {
            self.sent.borrow_mut().push(format!("close {id}"));
            Ok(())
        }
    }

    #[test]
    fn la_liste_distingue_ecran_distance_et_deconnexion() {
        let mut gone = session(2, State::Disconnected, r"EXEMPLE\a.petit", "");
        gone.left = Some(60 * 60 * 9);
        gone.idle = Some(-5);
        let c = fake(vec![session(0, State::Other, "", "Services"), gone, session(5, State::Other, r"EXEMPLE\", "x"), session(3, State::Active, r"EXEMPLE\b.noir", "RDP-Tcp#4"), session(1, State::Active, r"EXEMPLE\c.martin", "Console")]);
        let out = read(&c).unwrap();
        let list = out["sessions"].as_array().unwrap();
        let brief: Vec<_> = list.iter().map(|s| (s["id"].as_u64().unwrap(), s["place"].as_str().unwrap(), s["state"].as_str().unwrap(), s["left"].as_i64())).collect();
        assert_eq!(brief, [(1, "Écran du poste", "Active", None), (3, "Bureau à distance", "Active", None), (2, "Emplacement non fourni", "Déconnectée", Some(540))]);
        assert_eq!((&list[0]["opened"], &list[0]["idle"], &list[2]["idle"]), (&json!(120), &json!(0), &json!(null)));
        assert_eq!(out["detail"], true);
    }
    #[test]
    fn un_refus_passe_a_la_lecture_simple_sans_inventer_d_etat() {
        let mut c = fake(vec![]);
        c.list = Err("Le poste refuse ce geste à distance.".into());
        assert_eq!(read(&c).unwrap_err(), "Le poste refuse ce geste à distance.");
        c.people = Ok([r"EXEMPLE\C.Martin", r"EXEMPLE\PC-01$", r"exemple\c.martin", r"EXEMPLE\Émile", r"EXEMPLE\émile", r"EXEMPLE\a.petit", r"EXEMPLE\"].map(String::from).into());
        let out = read(&c).unwrap();
        assert_eq!(out["sessions"], json!([{"user":r"EXEMPLE\a.petit"},{"user":r"EXEMPLE\C.Martin"},{"user":r"EXEMPLE\Émile"}]));
        assert_eq!(out["detail"], false);
        assert!(out["warning"].as_str().unwrap().starts_with("Le poste refuse"));
        let wanted = key(&session(1, State::Active, r"EXEMPLE\c.martin", "Console"));
        assert!(close(&c, &wanted, &|| false, Duration::ZERO).is_err() && c.sent.borrow().is_empty());
    }
    #[test]
    fn un_geste_vise_la_session_relue_et_elle_seule() {
        let one = session(1, State::Active, r"EXEMPLE\c.martin", "Console");
        let c = fake(vec![one.clone(), session(2, State::Active, r"EXEMPLE\b.noir", "RDP-Tcp#1")]);
        // Même numéro, autre personne ou autre ouverture : la session a été remplacée.
        for (field, v) in [("user", json!(r"EXEMPLE\x")), ("logon", json!("1")), ("id", json!(9))] {
            let mut wanted = key(&one);
            wanted[field] = v;
            assert_eq!(close(&c, &wanted, &|| false, Duration::ZERO).unwrap_err(), GONE);
            assert_eq!(tell(&c, &wanted, "Bonjour", &|| false).unwrap_err(), GONE);
        }
        for stop in [close(&c, &key(&one), &|| true, Duration::ZERO), tell(&c, &key(&one), "Bonjour", &|| true)] {
            assert_eq!(stop.unwrap_err(), STOPPED);
        }
        assert!(c.sent.borrow().is_empty());
        tell(&c, &key(&one), " Bonjour\nRedémarrage à midi ", &|| false).unwrap();
        c.linger.set(3);
        let out = close(&c, &key(&one), &|| false, Duration::ZERO).unwrap();
        assert!(out["message"].as_str().unwrap().contains("confirmée"));
        assert_eq!(*c.sent.borrow(), ["tell 1 Bonjour\r\nRedémarrage à midi", "close 1"]);
        let c = fake(vec![one.clone()]);
        c.linger.set(99);
        assert!(close(&c, &key(&one), &|| false, Duration::ZERO).unwrap_err().contains("encore visible"));
        assert_eq!(c.sent.borrow().len(), 1, "aucune seconde demande");
        let c = fake(vec![one.clone()]);
        c.lost.set(true);
        let doubt = close(&c, &key(&one), &|| false, Duration::ZERO).unwrap_err();
        assert!(doubt.contains("n’est pas connu") && !doubt.contains("visible"), "{doubt}");
    }
    #[test]
    fn sans_heure_d_ouverture_aucun_geste() {
        let mut one = session(3, State::Active, r"EXEMPLE\c.martin", "Console");
        one.logon = 0;
        let c = fake(vec![one.clone()]);
        assert_eq!(close(&c, &key(&one), &|| false, Duration::ZERO).unwrap_err(), UNSURE);
        assert_eq!(tell(&c, &key(&one), "Bonjour", &|| false).unwrap_err(), UNSURE);
        assert!(c.sent.borrow().is_empty());
    }
    #[test]
    fn message_court_et_lisible() {
        assert_eq!(message("  a\r\nb  ").unwrap(), "a\r\nb");
        assert!(message(&"é".repeat(240)).is_ok());
        for bad in ["", "  \n ", &"é".repeat(241), "a\u{0}b", "a\tb", "a\u{202e}b"] {
            assert_eq!(message(bad).unwrap_err(), TEXT);
        }
    }
    #[test]
    fn le_rappel_nomme_qui_serait_coupe() {
        let gone = session(2, State::Disconnected, r"EXEMPLE\a.petit", "");
        let mut out = read(&fake(vec![session(1, State::Active, r"EXEMPLE\c.martin", "Console"), gone])).unwrap();
        out["at"] = json!("30/12/2026 09:12");
        assert_eq!(reminder(&out).unwrap(), r"Sessions lues le 30/12/2026 09:12, qui seront fermées : EXEMPLE\c.martin (active), EXEMPLE\a.petit (déconnectée).");
        let many: Vec<_> = (0..7).map(|i| json!({"user":format!("u{i}")})).collect();
        assert!(reminder(&json!({"at":"x","sessions":many})).unwrap().ends_with("u4, 2 autres."));
        assert!(reminder(&json!({"at":"x","sessions":many[..6]})).unwrap().ends_with("u4, 1 autre."));
        assert!(reminder(&json!({"at":"x","sessions":[]})).unwrap().starts_with("Aucune session"));
        assert!(reminder(&json!({"at":"x"})).is_none() && reminder(&json!({"sessions":[]})).is_none());
    }
    #[test]
    fn un_detail_refuse_ne_se_rappelle_pas_comme_aucune_session() {
        let mut c = fake(vec![]);
        c.list = Err("Détail refusé.".into());
        c.people = Ok(vec![r"EXEMPLE\c.martin".into()]);
        let mut out = read(&c).unwrap();
        out["at"] = json!("30/12/2026 09:12");
        // Des noms vus par Windows ne disent pas quelles sessions sont ouvertes.
        assert_eq!(reminder(&out).unwrap(), r"Personnes vues par Windows le 30/12/2026 09:12, sans le détail des sessions : EXEMPLE\c.martin.");
        out["sessions"] = json!([]);
        assert_eq!(reminder(&out).unwrap(), "Aucune personne vue par Windows le 30/12/2026 09:12, mais le poste a refusé le détail des sessions.");
    }
    #[test]
    fn la_raison_du_bouton_grise_vient_de_la_lecture() {
        let known = session(1, State::Active, r"EXEMPLE\c.martin", "Console");
        let mut unknown = session(2, State::Active, r"EXEMPLE\a.petit", "Console");
        unknown.logon = 0;
        let out = read(&fake(vec![known, unknown])).unwrap();
        let why = |i: usize| out["sessions"][i]["why"].as_str().unwrap();
        assert!(why(0).is_empty() && why(1).contains("l’heure d’ouverture") && !why(1).contains("envoyé"), "{}", why(1));
    }
}
