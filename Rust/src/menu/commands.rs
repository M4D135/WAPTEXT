//! La console encode un tableau de commandes UTF-8 en Base64.
//! Les objets tiers sont recopiés textuellement au retrait, sans conversion
//! des dates, des grands entiers ou des propriétés inconnues.
use super::{io, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::de::{Deserializer, MapAccess, Visitor};
use serde_json::{json, value::RawValue, Value};
use std::path::Path;
const ACTIONS: &[(&str, &str)] = &[
    ("WAPTEXT", "Accueil"),
    ("Postes WAPTEXT", "Postes"),
    ("Ping", "Ping"),
    ("C$", "Partage"),
    ("LAPS", "Laps"),
    ("OU-W11", "Ou"),
    ("Renommer", "Renommer"),
    ("Reboot", "Reboot"),
    ("Reboot + suivi", "Suivi"),
    ("Compte", "Compte"),
    ("Service WAPT", "Service"),
    ("Cache WAPT", "Cache"),
    ("Journaux", "Journaux"),
    ("Inventaire", "Inventaire"),
    ("Gérer le menu", "Menu"),
    ("Tableau de bord", "Parc"),
    ("Requêtes WAPT", "Requetes"),
    ("Boîte à outils", "Toolbox"),
];
const REFERENCE: &str = r"C:\WXDEMOAPP\WAPTEXT\WAPTEXT.exe";
const INVALID: &str = "Menu WAPT invalide. Vérifiez le tableau JSON UTF-8 encodé en Base64.";
const TEMPLATE: &str = "Le modèle wapt_tools.json ne correspond pas aux 18 commandes WAPTEXT.";

#[derive(Default, Debug, PartialEq)]
struct Command {
    name: String,
    executable: String,
    arguments: String,
    standard: bool,
}

fn arguments(action: &str) -> String {
    let mut args = format!("--outil {action}");
    if !matches!(action, "Postes" | "Compte" | "Menu" | "Parc" | "Requetes") {
        args.push_str(r#" --poste "{{computer_name}}" --dns "{computer_fqdn}""#);
    }
    if matches!(action, "Accueil" | "Ping") {
        args.push_str(r#" --ip "{ip}""#)
    }
    args
}
fn commands(executable: &str) -> Vec<Command> {
    ACTIONS
        .iter()
        .map(|(name, action)| Command {
            name: name.to_string(),
            executable: executable.to_owned(),
            arguments: arguments(action),
            standard: true,
        })
        .collect()
}

// Un champ de commande répété, y compris avec une autre casse, rend le
// retrait ambigu. Les valeurs d'extension ne sont jamais interprétées.
struct Fields;
impl<'de> Visitor<'de> for Fields {
    type Value = Command;
    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("une commande WAPT")
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> std::result::Result<Command, A::Error> {
        use serde::de::Error;
        let mut row = Command {
            standard: true,
            ..Default::default()
        };
        let mut present = [false; 3];
        while let Some(key) = map.next_key::<String>()? {
            let value = map.next_value::<&RawValue>()?;
            let k = key.to_ascii_lowercase();
            let (field, index) = match k.as_str() {
                "name" => (&mut row.name, 0),
                "executable" => (&mut row.executable, 1),
                "arguments" => (&mut row.arguments, 2),
                _ => {
                    row.standard = false;
                    continue;
                }
            };
            if present[index] {
                return Err(A::Error::custom("champ ambigu"));
            }
            present[index] = true;
            if k != key {
                row.standard = false
            }
            match serde_json::from_str::<String>(value.get()) {
                Ok(s) => *field = s,
                Err(_) => row.standard = false,
            }
        }
        if row.name.trim().is_empty() || row.executable.trim().is_empty() {
            return Err(A::Error::custom("commande incomplète"));
        }
        row.standard &= present[2];
        Ok(row)
    }
}
fn parse(s: &str) -> Result<Vec<(&str, Command)>> {
    let rows: Vec<&RawValue> =
        serde_json::from_str(s.trim_start_matches('\u{feff}')).map_err(|_| INVALID)?;
    rows.into_iter()
        .map(|v| {
            let raw = v.get();
            let cmd = (&mut serde_json::Deserializer::from_str(raw))
                .deserialize_map(Fields)
                .map_err(|_| INVALID)?;
            Ok((raw, cmd))
        })
        .collect()
}
fn decode(value: &str) -> Result<String> {
    if value.is_empty() {
        return Ok("[]".into());
    }
    String::from_utf8(STANDARD.decode(value).map_err(|_| INVALID)?).map_err(|_| INVALID.into())
}
fn serialize(commands: &[Command]) -> String {
    let rows = commands
        .iter()
        .map(|r| json!({"executable":r.executable,"arguments":r.arguments,"name":r.name}))
        .collect::<Vec<_>>();
    serde_json::Value::Array(rows).to_string()
}
#[cfg(test)]
pub fn template() -> String {
    serialize(&commands(REFERENCE))
}

fn show(r: &Command) -> Value {
    json!({"name":r.name,"program":r.executable,"arguments":r.arguments})
}
/// Nombre de commandes d'un menu enregistré, ou rien s'il est illisible.
pub fn count(value: &str) -> Option<usize> {
    parse(&decode(value).ok()?).ok().map(|rows| rows.len())
}

pub struct Pack(Vec<Command>);
impl Pack {
    pub fn load(root: &Path, validate: bool) -> Result<Self> {
        if validate {
            let bytes =
                io::read(&root.join("wapt_tools.json"), 128 * 1024).map_err(|_| TEMPLATE)?;
            let raw = std::str::from_utf8(&bytes).map_err(|_| TEMPLATE)?;
            if parse(raw)
                .map_err(|_| TEMPLATE)?
                .into_iter()
                .map(|(_, r)| r)
                .ne(commands(REFERENCE))
            {
                return Err(TEMPLATE.into());
            }
        }
        let path = root.join("WAPTEXT.exe");
        let text = path
            .to_str()
            .filter(|s| !s.chars().any(|c| c.is_control() || "\"{}%".contains(c)))
            .ok_or("Chemin de WAPTEXT.exe invalide.")?;
        Ok(Self(commands(text)))
    }
    pub fn encoded(&self) -> String {
        STANDARD.encode(serialize(&self.0))
    }
    /// Ce que le remplacement changerait, sans rien écrire. Une commande se
    /// reconnaît à son programme et à ses arguments, puis à son nom : un
    /// renommage est une modification, pas un retrait suivi d'un ajout. Un champ
    /// que la console ne connaît pas est signalé, car le remplacement le perd.
    pub fn compare(&self, value: &str) -> Result<Value> {
        let text = decode(value)?;
        let rows = parse(&text)?;
        let mut left = rows.iter().map(|(_, r)| r).collect::<Vec<_>>();
        let mut rest = self.0.iter().collect::<Vec<_>>();
        let (mut same, mut changed) = (Vec::new(), Vec::new());
        type Match = fn(&Command, &Command) -> bool;
        let rules: [Match; 2] = [
            |a, b| a.executable == b.executable && a.arguments == b.arguments,
            |a, b| a.name == b.name,
        ];
        for rule in rules {
            rest.retain(|new| {
                let Some(i) = left.iter().position(|old| rule(old, new)) else {
                    return true;
                };
                let old = left.remove(i);
                if old == *new {
                    same.push(show(new));
                } else {
                    changed.push(json!({"before":show(old),"after":show(new)}));
                }
                false
            });
        }
        let list = |rows: &[&Command]| rows.iter().map(|r| show(r)).collect::<Vec<_>>();
        Ok(
            json!({"current":rows.len(),"proposed":self.0.len(),"same":same,"changed":changed,
            "added":list(&rest),"removed":list(&left),
            "unread":rows.iter().filter(|(_, r)| !r.standard).count()}),
        )
    }
    pub fn filtered(&self, value: &str) -> Result<(String, usize, usize)> {
        let text = decode(value)?;
        let rows = parse(&text)?;
        let kept = rows
            .iter()
            .filter(|(_, r)| {
                let previous = r.standard
                    && r.name == "Liste WAPT"
                    && r.arguments == "--outil Liste"
                    && r.executable == self.0[0].executable;
                !previous && !self.0.contains(r)
            })
            .map(|(s, _)| *s)
            .collect::<Vec<_>>();
        let removed = rows.len() - kept.len();
        let out = if removed == 0 {
            value.to_string()
        } else {
            STANDARD.encode(format!("[{}]", kept.join(",")))
        };
        Ok((out, removed, kept.len()))
    }
}
