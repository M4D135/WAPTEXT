//! Relais v1, sur les deux flux hérités. Un seul relevé, uniquement des agrégats.
//! Le texte reçu ne rejoint jamais le routeur de commandes de la console.
use super::Controller;
use crate::lectures::{self, COMMANDS};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::io::{BufRead, Read, Write};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TryRecvError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const LIMIT: usize = 16_384;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Call {
    v: u8,
    op: String,
    id: u64,
    revision: u64,
    name: String,
    args: Map<String, Value>,
}

fn read(input: &mut impl BufRead) -> Option<Call> {
    let mut line = Vec::new();
    input
        .take(LIMIT as u64 + 1)
        .read_until(b'\n', &mut line)
        .ok()?;
    if line.len() > LIMIT || line.last() != Some(&b'\n') || line.first() != Some(&b'{') {
        return None;
    }
    serde_json::from_slice(&line).ok()
}

fn write(output: &mut impl Write, value: &Value) -> std::io::Result<()> {
    let mut bytes = serde_json::to_vec(value)?;
    if bytes.len() >= LIMIT {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    bytes.push(b'\n');
    output.write_all(&bytes)?;
    output.flush()
}

struct Session {
    revision: u64,
    expires: u64,
    deadline: Instant,
    last: u64,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

impl Session {
    fn new(revision: u64) -> Self {
        Self {
            revision,
            expires: now() + 300,
            deadline: Instant::now() + Duration::from_secs(300),
            last: 0,
        }
    }

    fn announce(&self) -> [Value; 3] {
        let revision = self.revision;
        let commands: Vec<_> = COMMANDS.iter().map(|(name, description)| {
            json!({"name":name, "description":description, "effect":"read", "params":{}})
        }).collect();
        [
            json!({"v":1,"op":"link","source":{"app":"WAPTEXT","reference":"inventory",
             "revision":revision,"title":"Inventaire WAPT","excerpt":"Comptages et sections autorisées.","draft":false}}),
            json!({"v":1,"op":"login","revision":revision,"account":"profil-local","role":"lecture",
             "expires":self.expires}),
            json!({"v":1,"op":"catalog","revision":revision,"page":0,"last":true,"commands":commands}),
        ]
    }

    fn active(&self, c: &Controller<'_>) -> bool {
        self.revision != 0
            && c.started
            && c.pending.is_none()
            && !c.session.perime()
            && self.revision == c.session.revision
            && lectures::allowed(&|id| c.off(id))
            && now() < self.expires
            && Instant::now() < self.deadline
    }

    fn answer(&mut self, c: &Controller<'_>, q: Call) -> Option<Value> {
        if !self.active(c)
            || q.revision != self.revision
            || q.op != "call"
            || q.v != 1
            || q.id <= self.last
            || !q.args.is_empty()
        {
            lectures::denied(&q.name, self.revision, q.id);
            return None;
        }
        self.last = q.id;
        let value = lectures::invoke(
            &q.name,
            &c.session.hosts,
            &|id| c.off(id),
            lectures::Origin::Relais,
            self.revision,
            Some(q.id),
        )?;
        Some(
            json!({"v":1,"op":"result","revision":self.revision,"id":q.id,"ok":true,"value":value}),
        )
    }
}

pub(super) struct Canal {
    incoming: Receiver<Call>,
    outgoing: SyncSender<Value>,
    session: Option<Session>,
    until: Instant,
}

impl Drop for Canal {
    fn drop(&mut self) {
        if self.session.is_some() {
            let _ = self.outgoing.try_send(json!({"v":1,"op":"revoke"}));
        }
    }
}

impl Canal {
    /// Les entrées et sorties lentes ne bloquent ni un masquage ni une fermeture.
    pub(super) fn open() -> std::io::Result<Self> {
        let (send, incoming) = sync_channel(1);
        let (outgoing, receive) = sync_channel(4);
        std::thread::Builder::new()
            .name("Relais-sortie".into())
            .spawn(move || {
                let mut out = std::io::stdout().lock();
                while let Ok(event) = receive.recv() {
                    if write(&mut out, &event).is_err() {
                        break;
                    }
                }
            })?;
        std::thread::Builder::new()
            .name("Relais-entrée".into())
            .spawn(move || {
                let mut input = std::io::stdin().lock();
                while let Some(call) = read(&mut input) {
                    if send.send(call).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self {
            incoming,
            outgoing,
            session: None,
            until: Instant::now() + Duration::from_secs(300),
        })
    }

    pub(super) fn linked(&self) -> bool {
        self.session.is_some()
    }

    pub(super) fn tick(&mut self, c: &Controller<'_>, valid: impl FnOnce() -> bool) -> bool {
        if self.session.is_none() {
            if Instant::now() >= self.until
                || !matches!(self.incoming.try_recv(), Err(TryRecvError::Empty))
            {
                return false;
            }
            if !c.started || c.session.revision == 0 {
                return true;
            }
            let session = Session::new(c.session.revision);
            if !session.active(c) || !valid() {
                return false;
            }
            let intro = session.announce();
            self.session = Some(session);
            return intro.into_iter().all(|v| self.outgoing.try_send(v).is_ok());
        }
        let Some(link) = self.session.as_mut().filter(|link| link.active(c)) else {
            return false;
        };
        match self.incoming.try_recv() {
            Err(TryRecvError::Empty) => true,
            Err(TryRecvError::Disconnected) => false,
            Ok(_) if !valid() => false,
            Ok(q) => link
                .answer(c, q)
                .is_some_and(|v| self.outgoing.try_send(v).is_ok()),
        }
    }
}

#[cfg(windows)]
pub(crate) fn consent() -> bool {
    use std::os::windows::io::AsRawHandle;
    use windows::core::w;
    use windows::Win32::{
        Foundation::HANDLE,
        Storage::FileSystem::{GetFileType, FILE_TYPE_PIPE},
        UI::WindowsAndMessaging::{MessageBoxW, IDYES, MB_DEFBUTTON2, MB_ICONQUESTION, MB_YESNO},
    };
    unsafe {
        if ![
            std::io::stdin().as_raw_handle(),
            std::io::stdout().as_raw_handle(),
        ]
        .iter()
        .all(|&h| !h.is_null() && GetFileType(HANDLE(h)) == FILE_TYPE_PIPE)
        {
            return false;
        }
        MessageBoxW(None,
            w!("Le programme qui lance WAPTEXT demande les comptages du parc et les noms des sections accessibles. Son identité n’est pas vérifiée par WAPTEXT. Autoriser ces lectures pendant cinq minutes pour ce relevé uniquement ?"),
            w!("WAPTEXT · Liaison locale"), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Cursor, path::Path};

    fn sample() -> Controller<'static> {
        let mut c = Controller::new(Path::new("."), crate::Launch::default());
        c.started = true;
        c.session.hosts = vec![
            json!({"status":"ERROR","name":"EXEMPLE-1"}),
            json!({"status":"TO-UPGRADE"}),
            json!({"status":"OK"}),
            json!({}),
        ]
        .into();
        c.session.revision = 7;
        c
    }

    fn call(name: &str, id: u64) -> Call {
        let data = json!({"op":"call","id":id,"revision":7,"v":1,"name":name,"args":{}});
        read(&mut Cursor::new(format!("{data}\n"))).unwrap()
    }

    #[test]
    fn deux_produits_sur_des_flux_prives() {
        let mut c = sample();
        c.disabled = json!(["Laps"]);
        let (send, incoming) = sync_channel(1);
        let (outgoing, messages) = sync_channel(4);
        let mut canal = Canal {
            incoming,
            outgoing,
            session: None,
            until: Instant::now() + Duration::from_secs(10),
        };
        assert!(canal.tick(&c, || true));
        for op in ["link", "login", "catalog"] {
            let v = messages.recv().unwrap();
            assert_eq!(v["op"], op);
            let mut line = Vec::new();
            write(&mut line, &v).unwrap();
            assert!(line.len() <= LIMIT && line.ends_with(b"\n"));
        }
        for (i, (name, _)) in COMMANDS.iter().enumerate() {
            send.send(call(name, i as u64 + 1)).unwrap();
            assert!(canal.tick(&c, || true));
            let v = messages.recv().unwrap();
            assert_eq!(v["id"], i + 1);
            assert!(!v.to_string().contains("EXEMPLE-1"));
            match i {
                0 => assert_eq!(v["value"], 4),
                1 => assert_eq!(
                    v["value"],
                    json!({"total":4,"ok":1,"upgrade":1,"error":1,"other":1})
                ),
                _ => assert!(!v["value"].as_array().unwrap().contains(&json!("Laps"))),
            }
        }
        send.send(call("inventory.count", 3)).unwrap();
        assert!(!canal.tick(&c, || true));
        drop(canal);
        assert_eq!(messages.recv().unwrap(), json!({"v":1,"op":"revoke"}));
    }

    #[test]
    fn refus_sans_effet_et_changements_de_contexte() {
        let mut c = sample();
        let mut s = Session::new(7);
        let mut q = call("inventory.count", 1);
        q.args.insert("cible".into(), json!("EXEMPLE-1"));
        assert!(s.answer(&c, q).is_none());
        assert!(s.answer(&c, call("deploy", 2)).is_none());
        assert!(s.answer(&c, call("inventory.count", 1)).is_none());
        c.session.revision = 8;
        assert!(s.answer(&c, call("inventory.count", 3)).is_none());
        c.session.revision = 7;
        c.disabled = json!(["Postes"]);
        assert!(!s.active(&c));
        c.disabled = json!([]);
        s.expires = 1;
        assert!(!s.active(&c));
        for wire in [vec![b'a'; LIMIT + 1], b"{}\n".to_vec(), vec![0xff, b'\n']] {
            assert!(read(&mut Cursor::new(wire)).is_none());
        }
    }
}

#[cfg(test)]
mod portable;
