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
    let mut session = waptext_config::Session::default();
    for line in io::stdin().lock().lines().map_while(Result::ok) {
        let reply = session.handle(&line);
        if reply["ok"] == true
            && reply["data"]["blocked"] == false
            && std::env::args().nth(1).as_deref() == Some("--zip")
        {
            use std::io::Write;
            io::stdout().write_all(&session.archive().unwrap()).unwrap();
            return;
        }
        println!("{reply}")
    }
}
