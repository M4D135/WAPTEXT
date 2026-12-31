//! État de protection d’un poste, en lecture seule. Chaque ligne vient d’une lecture distincte :
//! un refus donne « Inconnu » sur cette ligne, jamais un état rassurant.
use super::*;

const UNKNOWN: &str = "unknown";
struct Line {
    key: &'static str,
    title: &'static str,
    state: &'static str,
    value: String,
    detail: String,
}
fn line(key: &'static str, title: &'static str, found: Res<(&'static str, String, String)>) -> Line {
    let (state, value, detail) =
        found.unwrap_or_else(|reason| (UNKNOWN, "Inconnu".into(), reason));
    Line { key, title, state, value, detail }
}
fn flag(row: &Row, key: &str) -> Option<bool> {
    match row.raw(key).to_ascii_lowercase().as_str() {
        "true" | "1" | "-1" => Some(true),
        "false" | "0" => Some(false),
        _ => None,
    }
}
fn missing(what: &str) -> String {
    format!("{what} : valeur absente de la réponse.")
}

fn defender(c: &dyn Cim) -> [Line; 2] {
    const TITLES: [&str; 2] = ["Microsoft Defender", "Signatures de Defender"];
    let read = || -> Res<Row> {
        let mut rows = c.query_in(
            Space::Defender,
            "SELECT AMRunningMode,AntivirusEnabled,RealTimeProtectionEnabled,IsTamperProtected,AntivirusSignatureAge,AntivirusSignatureLastUpdated FROM MSFT_MpComputerStatus",
            2,
        )?;
        rows.pop().filter(|_| rows.is_empty()).ok_or_else(|| missing("Defender"))
    };
    match read() {
        Err(e) => [
            line("defender", TITLES[0], Err(e.clone())),
            line("signatures", TITLES[1], Err(e)),
        ],
        Ok(row) => {
            let mode = row.raw("AMRunningMode");
            // En mode passif, un autre antivirus protège le poste : son état n’est pas lu ici.
            let passive = mode.to_ascii_lowercase().contains("passive");
            let guard = match (flag(&row, "AntivirusEnabled"), flag(&row, "RealTimeProtectionEnabled")) {
                _ if passive => Ok((UNKNOWN, "Mode passif".into(), "Un autre antivirus est déclaré. Son état n’est pas lu.".into())),
                (Some(true), Some(true)) => Ok(("ok", "Protection en temps réel active".into(),
                    match flag(&row, "IsTamperProtected") {
                        Some(true) => "Protection contre les falsifications active.".into(),
                        Some(false) => "Protection contre les falsifications inactive.".into(),
                        None => String::new(),
                    })),
                (Some(true), Some(false)) => Ok(("bad", "Protection en temps réel arrêtée".into(), String::new())),
                (Some(false), _) => Ok(("bad", "Antivirus arrêté".into(), "Un autre antivirus peut protéger ce poste. À vérifier sur place.".into())),
                _ => Err(missing("Defender")),
            };
            let updated = row.time("AntivirusSignatureLastUpdated").map(stamp);
            let age = match row.num("AntivirusSignatureAge") {
                // 65535 : signatures jamais reçues.
                Some(days) if days >= 65535 => Ok(("bad", "Jamais reçues".into(), String::new())),
                Some(days) => Ok((
                    if days > 7 { "bad" } else if days > 2 { "warn" } else { "ok" },
                    match days {
                        0 => "Du jour".into(),
                        1 => "1 jour".into(),
                        _ => format!("{days} jours"),
                    },
                    updated.map(|t| format!("Dernière mise à jour le {t}.")).unwrap_or_default(),
                )),
                None => Err(missing("Signatures")),
            };
            [line("defender", TITLES[0], guard), line("signatures", TITLES[1], age)]
        }
    }
}

fn encryption(c: &dyn Cim, system: &str) -> Res<(&'static str, String, String)> {
    let rows = c.query_in(
        Space::Encryption,
        "SELECT DriveLetter,ProtectionStatus,VolumeType FROM Win32_EncryptableVolume",
        26,
    )?;
    let shown = |r: &Row| match r.num("ProtectionStatus") {
        Some(1) => "protégé",
        Some(0) => "non protégé",
        // 2 : volume verrouillé, l’état ne peut pas être lu.
        _ => "état inconnu",
    };
    let main = rows
        .iter()
        .find(|r| r.is("DriveLetter", system))
        .ok_or("Le disque système n’apparaît pas dans la réponse.")?;
    let others: Vec<_> = rows
        .iter()
        .filter(|r| !r.is("DriveLetter", system) && !r.raw("DriveLetter").is_empty())
        .map(|r| format!("{} {}", r.text("DriveLetter"), shown(r)))
        .collect();
    let detail = if others.is_empty() {
        String::new()
    } else {
        format!("Autres volumes : {}.", others.join(", "))
    };
    let state = match main.num("ProtectionStatus") {
        Some(1) => "ok",
        Some(0) => "warn",
        _ => UNKNOWN,
    };
    Ok((state, format!("{system} {}", shown(main)), detail))
}

fn firewall(c: &dyn Cim) -> Res<(&'static str, String, String)> {
    let service = c.one("SELECT State FROM Win32_Service WHERE Name='MpsSvc'")?;
    if service.raw("State").is_empty() {
        return Err(missing("Service du pare-feu"));
    }
    if !service.is("State", "Running") {
        return Ok(("bad", "Service du pare-feu non démarré".into(), String::new()));
    }
    let rows = c.query_in(
        Space::Firewall,
        "SELECT Name,Enabled FROM MSFT_NetFirewallProfile",
        8,
    )?;
    let mut off = Vec::new();
    let mut open = Vec::new();
    let mut unread = false;
    for (name, title) in [("Domain", "domaine"), ("Private", "privé"), ("Public", "public")] {
        match rows.iter().find(|r| r.is("Name", name)).and_then(|r| r.num("Enabled")) {
            Some(1) => (),
            Some(0) => off.push(title),
            // 2 : non réglé sur le poste, la valeur vient d’une stratégie ou de Windows.
            Some(2) => open.push(title),
            _ => unread = true,
        }
    }
    let note = "Réglage du poste. Une stratégie de groupe peut le remplacer.";
    if !off.is_empty() {
        return Ok(("warn", format!("Désactivé : {}", off.join(", ")), note.into()));
    }
    if unread {
        return Err(missing("Profils du pare-feu"));
    }
    if !open.is_empty() {
        return Ok((UNKNOWN, format!("Non réglé sur le poste : {}", open.join(", ")), note.into()));
    }
    Ok(("ok", "Actif sur les trois profils".into(), note.into()))
}

fn remote_desktop(c: &dyn Cim) -> Res<(&'static str, String, String)> {
    let mut rows = c.query_in(
        Space::Terminal,
        "SELECT AllowTSConnections FROM Win32_TerminalServiceSetting",
        2,
    )?;
    let row = rows.pop().filter(|_| rows.is_empty()).ok_or_else(|| missing("Bureau à distance"))?;
    match flag(&row, "AllowTSConnections") {
        Some(false) => Ok(("ok", "Désactivé".into(), String::new())),
        Some(true) => {
            let nla = c
                .query_in(
                    Space::Terminal,
                    "SELECT UserAuthenticationRequired FROM Win32_TSGeneralSetting WHERE TerminalName='RDP-Tcp'",
                    1,
                )
                .ok()
                .and_then(|r| flag(r.first()?, "UserAuthenticationRequired"));
            // Ouvert n’est pas une faute : le technicien s’en sert. Sans authentification préalable, si.
            Ok(match nla {
                Some(true) => ("info", "Activé".into(), "Authentification exigée avant l’ouverture.".into()),
                Some(false) => ("warn", "Activé".into(), "Ouverture sans authentification préalable.".into()),
                None => ("info", "Activé".into(), "Authentification préalable non lue.".into()),
            })
        }
        None => Err(missing("Bureau à distance")),
    }
}

pub(super) fn read(c: &dyn Cim, os: &Row, stop: Stop<'_>) -> Res<Value> {
    let system = os.raw("SystemDrive");
    let system = if system.is_empty() { "C:" } else { system };
    let [guard, signatures] = defender(c);
    let mut lines = vec![guard, signatures];
    check(stop)?;
    lines.push(line("encryption", "Chiffrement BitLocker", encryption(c, system)));
    check(stop)?;
    lines.push(line("firewall", "Pare-feu Windows", firewall(c)));
    check(stop)?;
    lines.push(line("remote", "Bureau à distance", remote_desktop(c)));
    let unread = lines.iter().filter(|l| l.state == UNKNOWN).count();
    Ok(json!({"at":stamp(OffsetDateTime::now_utc()),"unread":unread,"lines":lines.iter().map(|l|
        json!({"key":l.key,"title":l.title,"state":l.state,"value":l.value,"detail":l.detail})).collect::<Vec<_>>()}))
}

#[cfg(test)]
mod tests {
    use super::*;
    type Rows = Vec<Vec<(&'static str, &'static str)>>;
    struct Fake(Vec<(&'static str, Res<Rows>)>);
    impl Fake {
        /// Remplace la réponse d’une classe.
        fn with(mut self, class: &'static str, rows: Res<Rows>) -> Self {
            self.0.retain(|(c, _)| *c != class);
            self.0.push((class, rows));
            self
        }
        fn healthy() -> Self {
            Self(vec![
                ("MSFT_MpComputerStatus", Ok(vec![vec![("AMRunningMode", "Normal"), ("AntivirusEnabled", "true"), ("RealTimeProtectionEnabled", "true"), ("IsTamperProtected", "true"), ("AntivirusSignatureAge", "1"), ("AntivirusSignatureLastUpdated", "20261230102030.000000+060")]])),
                ("Win32_EncryptableVolume", Ok(vec![vec![("DriveLetter", "D:"), ("ProtectionStatus", "0")], vec![("DriveLetter", "C:"), ("ProtectionStatus", "1")], vec![("ProtectionStatus", "0")]])),
                ("Win32_Service", Ok(vec![vec![("State", "Running")]])),
                ("MSFT_NetFirewallProfile", Ok(vec![vec![("Name", "Domain"), ("Enabled", "1")], vec![("Name", "Private"), ("Enabled", "1")], vec![("Name", "Public"), ("Enabled", "1")]])),
                ("Win32_TerminalServiceSetting", Ok(vec![vec![("AllowTSConnections", "0")]])),
                ("Win32_TSGeneralSetting", Ok(vec![vec![("UserAuthenticationRequired", "1")]])),
            ])
        }
        fn lines(&self) -> Vec<(String, String)> {
            let os = row(&[("SystemDrive", "C:")]);
            let out = read(self, &os, &|| false).unwrap();
            let text = |v: &Value| v.as_str().unwrap().to_owned();
            let lines = out["lines"].as_array().unwrap();
            assert_eq!(out["unread"], lines.iter().filter(|l| l["state"] == UNKNOWN).count());
            lines.iter().map(|l| (text(&l["state"]), text(&l["value"]))).collect()
        }
    }
    impl Cim for Fake {
        fn query(&self, q: &str, limit: usize) -> Res<Vec<Row>> {
            self.query_in(Space::Base, q, limit)
        }
        fn query_in(&self, space: Space, q: &str, _: usize) -> Res<Vec<Row>> {
            assert!(!q.contains('*'));
            let class = q.split(" FROM ").nth(1).unwrap().split(' ').next().unwrap();
            let expected = match class {
                "MSFT_MpComputerStatus" => Space::Defender,
                "Win32_EncryptableVolume" => Space::Encryption,
                "MSFT_NetFirewallProfile" => Space::Firewall,
                "Win32_Service" => Space::Base,
                _ => Space::Terminal,
            };
            assert_eq!(space, expected);
            let rows = &self.0.iter().find(|(c, _)| *c == class).unwrap().1;
            rows.clone().map(|rows| rows.iter().map(|r| row(r)).collect())
        }
        fn invoke(&self, _: Method<'_>) -> Res<u32> {
            panic!("lecture uniquement")
        }
    }

    #[test]
    fn un_poste_protege_et_ses_volumes_secondaires() {
        let c = Fake::healthy();
        let states: Vec<_> = c.lines().into_iter().map(|(s, _)| s).collect();
        assert_eq!(states, ["ok"; 5]);
        let out = read(&c, &Row::default(), &|| false).unwrap();
        assert_eq!(out["lines"][2]["detail"], "Autres volumes : D: non protégé.");
        assert_eq!(out["lines"][1]["value"], "1 jour");
        assert_eq!(read(&c, &Row::default(), &|| true).unwrap_err(), STOPPED);
    }
    #[test]
    fn une_lecture_refusee_n_efface_pas_les_autres_et_ne_rassure_jamais() {
        for (class, lost) in [("MSFT_MpComputerStatus", vec![0, 1]), ("Win32_EncryptableVolume", vec![2]), ("Win32_Service", vec![3]), ("MSFT_NetFirewallProfile", vec![3]), ("Win32_TerminalServiceSetting", vec![4])] {
            for bad in [Err(NO_SPACE.to_string()), Ok(vec![]), Ok(vec![vec![]])] {
                let lines = Fake::healthy().with(class, bad).lines();
                for (i, (state, value)) in lines.iter().enumerate() {
                    assert_eq!(state == UNKNOWN, lost.contains(&i), "{class} ligne {i} : {state} {value}");
                }
            }
        }
    }
    #[test]
    fn chaque_defaut_est_nomme() {
        let guard = |pairs: Vec<(&'static str, &'static str)>| Fake::healthy().with("MSFT_MpComputerStatus", Ok(vec![pairs])).lines();
        let on = ("AntivirusEnabled", "true");
        assert_eq!(guard(vec![on, ("RealTimeProtectionEnabled", "false")])[0].0, "bad");
        assert_eq!(guard(vec![("AntivirusEnabled", "false")])[0].1, "Antivirus arrêté");
        assert_eq!(guard(vec![on])[0].0, UNKNOWN);
        assert_eq!(guard(vec![("AMRunningMode", "SxS Passive Mode"), on, ("RealTimeProtectionEnabled", "true")])[0], (UNKNOWN.into(), "Mode passif".into()));
        for (age, state, value) in [("0", "ok", "Du jour"), ("2", "ok", "2 jours"), ("3", "warn", "3 jours"), ("7", "warn", "7 jours"), ("8", "bad", "8 jours"), ("65535", "bad", "Jamais reçues"), ("x", UNKNOWN, "Inconnu")] {
            assert_eq!(guard(vec![("AntivirusSignatureAge", age)])[1], (state.into(), value.into()));
        }
        let disk = |status| Fake::healthy().with("Win32_EncryptableVolume", Ok(vec![vec![("DriveLetter", "c:"), ("ProtectionStatus", status)]])).lines()[2].clone();
        assert_eq!(disk("0"), ("warn".into(), "C: non protégé".into()));
        assert_eq!(disk("2"), (UNKNOWN.into(), "C: état inconnu".into()));
        let wall = |public| Fake::healthy().with("MSFT_NetFirewallProfile", Ok(vec![vec![("Name", "Domain"), ("Enabled", "1")], vec![("Name", "Private"), ("Enabled", "1")], vec![("Name", "Public"), ("Enabled", public)]])).lines()[3].clone();
        assert_eq!(wall("0"), ("warn".into(), "Désactivé : public".into()));
        assert_eq!(wall("2"), (UNKNOWN.into(), "Non réglé sur le poste : public".into()));
        // Un profil absent de la réponse n’est pas un profil non réglé. Un profil coupé reste signalé.
        let two = |private| Fake::healthy().with("MSFT_NetFirewallProfile", Ok(vec![vec![("Name", "Domain"), ("Enabled", "1")], vec![("Name", "Private"), ("Enabled", private)]])).lines()[3].clone();
        assert_eq!([two("1"), two("0")], [(UNKNOWN.into(), "Inconnu".into()), ("warn".into(), "Désactivé : privé".into())]);
        for state in ["Stopped", "Start Pending"] {
            assert_eq!(Fake::healthy().with("Win32_Service", Ok(vec![vec![("State", state)]])).lines()[3], ("bad".into(), "Service du pare-feu non démarré".into()));
        }
        let open = |nla: Res<Rows>| Fake::healthy().with("Win32_TerminalServiceSetting", Ok(vec![vec![("AllowTSConnections", "1")]])).with("Win32_TSGeneralSetting", nla).lines()[4].0.clone();
        assert_eq!([open(Ok(vec![vec![("UserAuthenticationRequired", "1")]])), open(Ok(vec![vec![("UserAuthenticationRequired", "0")]])), open(Err("refus".into()))], ["info", "warn", "info"]);
    }
}
