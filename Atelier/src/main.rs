#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod gui;
#[cfg(windows)]
fn main() {
    if let Err(e) = gui::run() {
        use windows::{
            core::{w, HSTRING},
            Win32::UI::WindowsAndMessaging::*,
        };
        unsafe {
            let _ = MessageBoxW(None, &HSTRING::from(e), w!("WAPTEXT Config"), MB_ICONERROR);
        }
    }
}
// Harnais de test hors Windows. Aucune sortie de données sans une requête locale explicite.
#[cfg(not(windows))]
fn main() {
    use std::io::{self, BufRead};
    let mut session = waptext_config::Session::installed();
    for line in io::stdin().lock().lines().map_while(Result::ok) {
        let reply = session.handle(&line);
        if reply["ok"] == true && reply["data"]["blocked"] == false {
            use std::io::Write;
            let file = match std::env::args().nth(1).as_deref() {
                Some("--zip") => Some(session.archive()),
                Some("--master") => Some(session.master()),
                _ => None,
            };
            if let Some(result) = file {
                match result {
                    Ok(bytes) => io::stdout().write_all(&bytes).unwrap(),
                    Err(_) => std::process::exit(1),
                }
                return;
            }
        }
        println!("{reply}")
    }
}
