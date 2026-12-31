//! Serveur HTTPS fictif des essais, sur 127.0.0.1 seulement. Une réponse préparée
//! par connexion et un certificat éphémère en mémoire. Il rend tout ce qu’il a
//! reçu, pour vérifier aussi ce qui n’aurait pas dû partir.
use rcgen::{CertificateParams, KeyPair};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Cert {
    Valid,
    OtherName,
    Expired,
    Future,
}

pub(crate) struct Recette {
    pub origin: String,
    pub pem: String,
    done: Arc<AtomicBool>,
    worker: std::thread::JoinHandle<Vec<String>>,
}

pub(crate) fn reply(status: u16, headers: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status} Essai\r\nContent-Type: application/json\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

/// Même réponse, envoyée après une attente, pour agir pendant l’échange.
#[cfg(not(windows))]
pub(crate) fn late(ms: u64, reply: String) -> String {
    format!("{ms}@{reply}")
}

impl Recette {
    pub(crate) fn new(replies: Vec<String>) -> Self {
        Self::with(Cert::Valid, replies)
    }
    pub(crate) fn with(kind: Cert, replies: Vec<String>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let origin = format!("https://{}", listener.local_addr().unwrap());
        let name = if kind == Cert::OtherName {
            "autre.exemple.invalid"
        } else {
            "127.0.0.1"
        };
        let mut params = CertificateParams::new(vec![name.into()]).unwrap();
        params
            .distinguished_name
            .push(rcgen::DnType::CommonName, name);
        match kind {
            Cert::Expired => params.not_after = rcgen::date_time_ymd(2020, 1, 2),
            Cert::Future => params.not_before = rcgen::date_time_ymd(2090, 1, 2),
            _ => (),
        }
        let key = KeyPair::generate().unwrap();
        let cert = params.self_signed(&key).unwrap();
        let config = Arc::new(
            rustls::ServerConfig::builder_with_provider(
                rustls::crypto::aws_lc_rs::default_provider().into(),
            )
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![cert.der().clone()],
                rustls::pki_types::PrivatePkcs8KeyDer::from(key.serialize_der()).into(),
            )
            .unwrap(),
        );
        let done = Arc::new(AtomicBool::new(false));
        let stop = done.clone();
        let worker = std::thread::spawn(move || {
            let mut replies = replies.into_iter();
            let mut seen = vec![];
            loop {
                match listener.accept() {
                    Ok((socket, _)) => {
                        socket.set_nonblocking(false).unwrap();
                        socket
                            .set_read_timeout(Some(Duration::from_secs(5)))
                            .unwrap();
                        let conn = rustls::ServerConnection::new(config.clone()).unwrap();
                        let io = rustls::StreamOwned::new(conn, socket);
                        seen.push(
                            answer(io, replies.next()).unwrap_or_else(|_| "refus TLS".into()),
                        );
                    }
                    Err(_) if stop.load(Ordering::SeqCst) => return seen,
                    Err(_) => std::thread::sleep(Duration::from_millis(3)),
                }
            }
        });
        Self {
            origin,
            pem: cert.pem(),
            done,
            worker,
        }
    }
    /// Demandes reçues, y compris une demande de trop.
    pub(crate) fn requests(self) -> Vec<String> {
        self.done.store(true, Ordering::SeqCst);
        self.worker.join().unwrap()
    }
}

fn answer(
    mut io: rustls::StreamOwned<rustls::ServerConnection, std::net::TcpStream>,
    reply: Option<String>,
) -> std::io::Result<String> {
    let mut reader = BufReader::new(&mut io);
    let mut head = String::new();
    while !head.ends_with("\r\n\r\n") {
        if reader.read_line(&mut head)? == 0 {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
    }
    let size = head
        .lines()
        .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|n| n.trim().parse::<usize>().unwrap()))
        .unwrap_or(0);
    let mut body = vec![0; size];
    reader.read_exact(&mut body)?;
    let Some(reply) = reply else {
        return Ok(format!("demande de trop · {head}"));
    };
    let reply = match reply.split_once('@') {
        Some((ms, rest)) if ms.bytes().all(|b| b.is_ascii_digit()) => {
            std::thread::sleep(Duration::from_millis(ms.parse().unwrap()));
            rest.to_owned()
        }
        _ => reply,
    };
    io.write_all(reply.as_bytes())?;
    io.flush()?;
    Ok(head + &String::from_utf8_lossy(&body))
}
