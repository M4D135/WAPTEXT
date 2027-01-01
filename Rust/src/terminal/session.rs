//! Session de démonstration isolée. Aucun accès au profil, au réseau ou au shell.
use crate::lectures;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::io::{BufRead, Read, Write};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    id: u64,
    name: String,
    args: Map<String, Value>,
}
fn send(w: &mut impl Write, value: Value) -> std::io::Result<()> {
    serde_json::to_writer(&mut *w, &value)?;
    w.write_all(b"\n")?;
    w.flush()
}
pub(super) fn run(r: &mut impl BufRead, w: &mut impl Write) -> std::io::Result<u8> {
    let hosts = super::demo();
    let mut commands=lectures::COMMANDS.iter().map(|(name,summary)|json!({"name":name,"description":summary,"effect":"read","params":{}})).collect::<Vec<_>>();
    commands.push(json!({"name":"commands.log","description":"Journal en mémoire","effect":"read","params":{}}));
    send(w, json!({"demo":true,"revision":1,"commands":commands}))?;
    let mut last = 0;
    loop {
        let mut line = Vec::new();
        if r.take(8193).read_until(b'\n', &mut line)? == 0 {
            return Ok(0);
        }
        let req = (line.len() <= 8192 && line.last() == Some(&b'\n'))
            .then(|| serde_json::from_slice::<Request>(&line).ok())
            .flatten();
        let Some(q) = req.filter(|q| q.id > last && q.args.is_empty()) else {
            send(
                w,
                json!({"ok":false,"code":2,"error":"Ligne invalide ou identifiant déjà utilisé."}),
            )?;
            return Ok(2);
        };
        last = q.id;
        let result = if q.name == "commands.log" {
            Some(lectures::journal())
        } else {
            lectures::invoke(
                &q.name,
                &hosts,
                &|_| false,
                lectures::Origin::Cli,
                1,
                Some(q.id),
            )
        };
        let Some(value) = result else {
            send(
                w,
                json!({"id":last,"ok":false,"code":4,"error":"Lecture non disponible."}),
            )?;
            return Ok(4);
        };
        send(
            w,
            json!({"id":last,"ok":true,"code":0,"revision":1,"value":value}),
        )?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn play(mut input: &[u8]) -> (u8, Vec<Value>) {
        let mut bytes = Vec::new();
        let code = run(&mut input, &mut bytes).unwrap();
        let lines = bytes
            .lines()
            .map(|s| serde_json::from_str(&s.unwrap()).unwrap())
            .collect();
        (code, lines)
    }
    #[test]
    fn meme_valeur_que_la_console_et_la_commande_unique() {
        let mut line = String::new();
        for (i, (name, _)) in lectures::COMMANDS.iter().enumerate() {
            line.push_str(&format!("{}\n", json!({"id":i+1,"name":name,"args":{}})));
        }
        let (code, lines) = play(line.as_bytes());
        assert_eq!(code, 0);
        assert!(lines[0]["demo"] == true && lines.len() == 4);
        for (i, (name, _)) in lectures::COMMANDS.iter().enumerate() {
            let (code, body, _) = super::super::answer(
                vec!["--json".into(), "--demo".into(), name.to_string().into()],
                std::io::empty(),
            );
            assert_eq!(code, 0);
            let cli: Value = serde_json::from_str(&body).unwrap();
            let hosts = super::super::demo();
            let v = crate::commands::run_with(
                name,
                &hosts,
                1,
                Some(&json!({"user":"demo"})),
                false,
                &|_| false,
            )
            .unwrap();
            assert_eq!(v["outputs"][0]["value"], lines[i + 1]["value"]);
            assert_eq!(cli["data"]["outputs"], v["outputs"]);
            assert!(
                crate::commands::run_with(name, &hosts, 1, Some(&json!({})), false, &|id| id
                    == "Postes")
                .is_err()
            );
        }
        assert_eq!(lines[1]["value"], 2844);
        assert_eq!(lines[2]["value"]["total"], 2844);
        assert_eq!(lines[3]["value"].as_array().unwrap().len(), 39);
        let twice = line.clone() + &line;
        assert_eq!(play(twice.as_bytes()).0, 2);
    }
    #[test]
    fn pas_de_commande_libre_ni_de_rejeu() {
        for raw in [
            b"{}".as_slice(),
            b"{}\n",
            b"\xff\n",
            &vec![b'a'; 8193],
            b"{\"id\":1,\"name\":\"inventory.count\",\"args\":{\"extra\":1}}\n",
        ] {
            assert_eq!(play(raw).0, 2);
        }
        assert_eq!(play(b"{\"id\":1,\"name\":\"open\",\"args\":{}}\n").0, 4)
    }
}
