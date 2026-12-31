//! Commandes gardées d’un lancement à l’autre, seulement si le technicien l’a demandé.
//! Le coffre les chiffre pour ce compte Windows. Sans fichier, rien n’est gardé.
use crate::{
    coffre::{Coffre, Usage},
    command_lang, string,
};
use serde_json::{json, Value};

type Res<T> = Result<T, String>;
const KEPT: usize = 80;

/// Lignes du compte WAPT connecté. `None` : l’option est coupée.
#[derive(Default)]
pub(crate) struct Memoire {
    owner: String,
    lines: Option<Vec<String>>,
}
impl Memoire {
    /// Relit le choix de ce compte. Un autre compte ne voit jamais ces lignes.
    fn load(&mut self, owner: &str) -> Res<()> {
        if self.owner != owner {
            let kept = Coffre::profile()?.read(Usage::Console, owner).map_err(|_| "Historique gardé illisible.")?;
            self.lines = kept.map(|k| {
                let list = k.value.as_array().map(Vec::as_slice).unwrap_or_default();
                list.iter().map(string).filter(|l| safe(l)).map(str::to_owned).collect()
            });
            self.owner = owner.into();
        }
        Ok(())
    }
    fn save(&self) -> Res<()> {
        Coffre::profile()?.write(Usage::Console, &self.owner, &json!(self.lines)).map(|_| ())
    }
    pub(crate) fn run(&mut self, op: &str, owner: &Value) -> Res<Value> {
        let owner = mark(owner);
        if op == "off" {
            // Un fichier illisible doit pouvoir être retiré : il n’est pas relu ici.
            Coffre::profile()?.erase(Usage::Console, &owner)?;
            *self = Self { owner, lines: None };
        } else {
            self.load(&owner)?;
            match op {
                "read" => (),
                "on" if self.lines.is_some() => (),
                "clear" if self.lines.is_none() => (),
                "on" | "clear" => {
                    let before = self.lines.replace(vec![]);
                    self.save().inspect_err(|_| self.lines = before)?;
                }
                _ => return Err("Choix d’historique invalide.".into()),
            }
        }
        Ok(json!({"on":self.lines.is_some(),"lines":self.lines}))
    }
    /// Ajoute une commande réussie. L’échec d’une écriture ne remet pas la commande en cause.
    pub(crate) fn add(&mut self, line: &str, owner: &Value) -> Res<()> {
        self.load(&mark(owner))?;
        let line = line.trim();
        let Some(lines) = self.lines.as_mut().filter(|_| safe(line)) else {
            return Ok(());
        };
        if lines.last().is_some_and(|l| l == line) {
            return Ok(());
        }
        lines.push(line.into());
        let extra = lines.len().saturating_sub(KEPT);
        lines.drain(..extra);
        self.save()
    }
}
fn mark(owner: &Value) -> String {
    format!("{}\n{}", string(&owner["server"]), string(&owner["user"]))
}
/// Une ligne relue par la console, faite de commandes connues et sans mot qui annonce un secret.
fn safe(line: &str) -> bool {
    const WORDS: [&str; 14] = [
        "password", "passphrase", "passwd", "passwort", "passcode", "secret", "motdepasse", "credential", "bearer",
        "authorization", "cookie", "token", "privatekey", "apikey",
    ];
    let low = line.to_lowercase();
    let flat: String = low.chars().filter(|c| c.is_alphanumeric()).collect();
    !WORDS.iter().any(|w| flat.contains(w))
        && !low
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| matches!(w, "pwd" | "mdp" | "pass" | "otp" | "totp"))
        && command_lang::parse(line).is_ok_and(|calls| {
            !calls.is_empty() && calls.iter().all(|c| super::known(&c.name) && !c.name.eq_ignore_ascii_case("clear"))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn owner(user: &str) -> Value {
        json!({"server":"https://wapt.exemple.test","user":user})
    }
    #[test]
    fn rien_n_est_garde_sans_demande_et_un_compte_ne_voit_que_ses_lignes() {
        let (a, b) = (owner("alpha"), owner("beta"));
        let mut m = Memoire::default();
        m.add("hosts.count", &a).unwrap();
        assert_eq!(m.run("read", &a).unwrap(), json!({"on":false,"lines":null}));
        assert_eq!(m.run("on", &a).unwrap(), json!({"on":true,"lines":[]}));
        for line in ["hosts.count", "hosts.count", " hosts.stats site ", "hosts.find \"mot de passe\"", "inconnue 1", "clear", "hosts.find ("] {
            m.add(line, &a).unwrap();
        }
        let kept = json!({"on":true,"lines":["hosts.count","hosts.stats site"]});
        assert_eq!(m.run("read", &a).unwrap(), kept);
        assert_eq!(m.run("read", &b).unwrap()["on"], false);
        // Un nouveau lancement relit le fichier.
        assert_eq!(Memoire::default().run("read", &a).unwrap(), kept);
        assert_eq!(m.run("clear", &a).unwrap(), json!({"on":true,"lines":[]}));
        assert_eq!(m.run("off", &a).unwrap()["on"], false);
        assert_eq!(Memoire::default().run("read", &a).unwrap()["on"], false);
        assert!(m.run("autre", &a).is_err());
    }
    #[test]
    fn la_liste_reste_bornee_et_un_mot_sensible_n_y_entre_pas() {
        let a = owner("alpha");
        let mut m = Memoire::default();
        m.run("on", &a).unwrap();
        for i in 0..KEPT + 5 {
            m.add(&format!("hosts.find PC-{i}"), &a).unwrap();
        }
        let lines = m.run("read", &a).unwrap()["lines"].take();
        assert_eq!(lines.as_array().unwrap().len(), KEPT);
        assert_eq!(lines[0], "hosts.find PC-5");
        for line in ["hosts.find password", "hosts.find \"Mot de passe\"", "hosts.find api_key", "hosts.find mdp", "hosts.find TOKEN-1"] {
            assert!(!safe(line), "{line}");
        }
        assert!(safe("let s=\"VA\"; hosts.filter(\"site\",s);"));
    }
}
