//! Campagne d'installation de la session WAPT. Un pas = un paquet sur une
//! vague. Les observations et le curseur restent côté Rust. Aucun envoi ici.
use crate::passage::{self, Found, Rule, Verdict};
use crate::{deploy, depot, string, waves};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

const CHANGED: &str =
    "Le dépôt ou le périmètre a changé. Vérifiez le dernier envoi puis refaites la simulation.";
const WAIT: &str =
    "Relisez les états WAPT. Aucune reprise sans vérification de l’étape précédente.";
const BAD: &str = "Données de campagne ambiguës ou incomplètes. Aucune demande préparée.";

// Un seul champ parmi les variantes d'un contrat ou plusieurs qui concordent.
// Jamais de valeur par défaut provenant de la demande ou d'un autre poste.
pub(super) fn field<'a>(row: &'a Value, keys: &[&str]) -> Result<&'a str, String> {
    let mut seen = "";
    for &key in keys {
        if row[key].is_null() {
            continue;
        }
        let value = row[key].as_str().ok_or(BAD)?.trim();
        if value.len() > 512
            || value.chars().any(|c| {
                c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
        {
            return Err(BAD.into());
        }
        if !value.is_empty() {
            if !seen.is_empty() && !value.eq_ignore_ascii_case(seen) {
                return Err(BAD.into());
            }
            seen = value;
        }
    }
    Ok(seen)
}

/// UUID du poste d’une ligne d’installation. WAPT 2.7 le nomme « host » quand la
/// demande choisit ses colonnes. Un nom à sa place ne désigne aucun poste.
pub(super) fn holder<'a>(row: &'a Value, keys: &[&str]) -> Result<&'a str, String> {
    Ok(match field(row, keys)? {
        "" => row["host"]
            .as_str()
            .filter(|id| deploy::valid_uuid(id))
            .unwrap_or(""),
        id => id,
    })
}

pub(super) fn basket(v: &Value) -> Result<Vec<String>, String> {
    let names = v["packages"].as_array().map(Vec::as_slice).unwrap_or_default();
    // Un nom qui n’est pas du texte est refusé comme un nom vide.
    deploy::basket(&names.iter().map(string).collect::<Vec<_>>())
}

// Ne jamais deviner la version qui sera retenue par trigger-action.
// Un nom absent, ambigu ou en conflit conserve sa place dans l'aperçu,
// mais empêche la préparation de l'ensemble de la campagne.
// Le dépôt juge aussi les dépendances : ce que l’agent ajoutera entre dans le
// verdict, donc une dépendance publiée ou retirée entre deux lectures se voit.
pub(super) fn project(names: &[String], rows: &[Value]) -> Result<Vec<Value>, String> {
    let verdicts = depot::Depot::read(rows)?.basket(names, None);
    let mut packages = Vec::new();
    for (name, verdict) in names.iter().zip(verdicts) {
        let mut variants = vec![];
        let mut conflict = false;
        for row in rows {
            let actual = field(row, &["package", "package_name"])?;
            let actual = if actual.is_empty() {
                field(row, &["name"])?
            } else {
                actual
            };
            if !actual.eq_ignore_ascii_case(name) {
                continue;
            }
            if variants.len() >= 128 {
                return Err("Plus de 128 variantes du même paquet.".into());
            }
            let conflicts = field(row, &["conflicts"])?;
            for term in conflicts
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let key = term.split([' ', '(']).next().unwrap_or("");
                if !deploy::valid_package(key) || names.iter().any(|s| s.eq_ignore_ascii_case(key))
                {
                    conflict = true;
                }
            }
            variants.push(json!({
                "name":actual,"version":field(row,&["version","package_version"])?,
                "architecture":field(row,&["architecture","arch"])?,
                "maturity":field(row,&["maturity"])?,
                "depends":field(row,&["depends"])?,"conflicts":conflicts,
                "id":field(row,&["package_uuid"])?,
                "checksum":field(row,&["md5sum"])?,
            }));
        }
        let told = verdict["reasons"].as_array().map(Vec::as_slice).unwrap_or_default();
        let stop = told.iter().find(|r| r["level"] == "blocked");
        let reason = match variants.as_slice() {
            [] => "Absent du catalogue",
            _ if conflict => "Conflit déclaré ou condition non reconnue",
            [v] if v["name"] != name.as_str() || string(&v["version"]).is_empty() => {
                "Nom ou version à vérifier"
            }
            [_] => stop.map_or("", |r| string(&r["text"])),
            _ => "Plusieurs variantes, choix de l’agent incertain",
        };
        packages.push(json!({"name":name,"variants":variants,"reason":reason,"level":verdict["level"],
            "notes":told.iter().map(|r| &r["text"]).collect::<Vec<_>>(),"adds":verdict["adds"]}));
    }
    Ok(packages)
}

/// Verdict montré à la page, sans identifiant de paquet ni empreinte.
pub(super) fn shown(packages: &[Value]) -> Value {
    let mut packages = packages.to_vec();
    for p in &mut packages {
        for v in p["variants"].as_array_mut().into_iter().flatten() {
            if let Some(fields) = v.as_object_mut() {
                fields.remove("id");
                fields.remove("checksum");
            }
        }
    }
    Value::Array(packages)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum State {
    Planned,
    Ready,
    Accepted,
    Failed,
    Unknown,
    Skipped,
    Blocked,
    Verified,
}

impl State {
    fn code(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Ready => "ready",
            Self::Accepted => "sent",
            Self::Failed => "failed",
            Self::Unknown => "unknown",
            Self::Skipped => "skipped",
            Self::Blocked => "blocked",
            Self::Verified => "verified",
        }
    }
    pub(super) fn eligible(self) -> bool {
        matches!(self, Self::Ready | Self::Skipped)
    }
}

pub(super) struct Campaign {
    id: String,
    names: Vec<String>,
    packages: Vec<Value>,
    scope: Value,
    plan: Value,
    settings: Value,
    rule: Rule,
    expires: Instant,
    wave: usize,
    package: usize,
    states: Vec<State>,
    lines: Vec<Line>,
    /// « S’arrêter » : plus rien ne se prépare tant que personne n’a choisi de poursuivre.
    halted: bool,
    inspected: bool,
    verified: usize,
    /// Places dont la demande a été acceptée avant la reprise, par étape.
    earlier: HashMap<(usize, usize), Vec<usize>>,
    /// Étape ouverte à la fermeture : ses demandes acceptées, l’échec déjà examiné et le
    /// nombre d’échecs. Sans eux, un échec survenu console fermée resterait une issue inconnue.
    open: Option<((usize, usize), Vec<Line>)>,
    /// Gardée sur ce PC : son avancement se réécrit à chaque étape.
    pub(super) kept: bool,
}

/// Ce qu’une étape sait d’un poste, en plus de son état.
#[derive(Clone, Default)]
struct Line {
    /// Une demande de cette campagne a été acceptée.
    accepted: bool,
    /// Dernière demande acceptée avant la reprise, dont l’issue n’a pas été relue depuis.
    resumed: bool,
    /// Laissée de côté par « Poursuivre ». Rien ne lui est renvoyé.
    aside: bool,
    fails: u8,
    /// Deuxième échec : une relecture doit suivre avant tout nouvel essai.
    hold: bool,
    /// Tâche vue dans la file du poste après une réponse perdue.
    queued: bool,
    /// Échec déjà examiné. WAPT garde sa ligne jusqu’à l’essai suivant.
    seen: Option<String>,
    read: Reading,
}
/// Dernière ligne WAPT de ce poste pour ce paquet.
#[derive(Clone, Default, PartialEq)]
struct Reading {
    version: String,
    audit: String,
    recent: Option<bool>,
    /// Trace d’une installation en erreur : date et version, pour reconnaître la même.
    error: Option<String>,
}

impl Campaign {
    pub(super) fn create(
        input: &Value,
        hosts: &[Value],
        revision: u64,
        id: String,
        read: impl FnOnce() -> Result<Vec<Value>, String>,
    ) -> Result<Self, String> {
        let names = basket(input)?;
        let rule = Rule::read(&input["rule"])?;
        let plan = waves::prepare(input, hosts, revision)?;
        let count = input["indices"].as_array().ok_or(BAD)?.len();
        deploy::pairs(count, names.len())?;
        let packages = project(&names, &read()?)?;
        let mut c = Self {
            id,
            names,
            packages,
            scope: input["indices"].clone(),
            plan,
            settings: json!({"pilot":input["pilot"],"size":input["size"],"mode":input["mode"],
                "online":input["online"],"rule":input["rule"]}),
            rule,
            expires: Instant::now() + Duration::from_secs(8 * 3600),
            wave: 0,
            package: 0,
            states: vec![],
            lines: vec![],
            halted: false,
            inspected: false,
            verified: 0,
            earlier: HashMap::new(),
            open: None,
            kept: false,
        };
        c.reset();
        Ok(c)
    }

    pub(super) fn contains(&self, name: &str) -> bool {
        self.names.iter().any(|n| n.eq_ignore_ascii_case(name))
    }

    pub(super) fn id(&self) -> &str {
        &self.id
    }

    fn indices(&self) -> &[Value] {
        self.plan["waves"][self.wave]["indices"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    fn reset(&mut self) {
        self.inspected = false;
        self.halted = false;
        self.states = vec![State::Planned; self.indices().len()];
        self.lines = match &self.open {
            Some((step, lines)) if *step == (self.wave, self.package) && lines.len() == self.states.len() => lines.clone(),
            _ => vec![Line::default(); self.states.len()],
        };
        for place in self.earlier.get(&(self.wave, self.package)).into_iter().flatten() {
            if let Some(line) = self.lines.get_mut(*place) {
                line.accepted = true;
            }
        }
    }

    fn valid(&self) -> bool {
        !self.states.is_empty()
            && Instant::now() < self.expires
            && self.packages.iter().all(|p| p["reason"] == "")
    }
    /// Une demande peut partir vers ce poste.
    fn free(&self, place: usize) -> bool {
        self.states[place].eligible() && !self.lines[place].aside
    }

    fn found(&self, place: usize) -> (Found, &'static str) {
        let line = &self.lines[place];
        match self.states[place] {
            // L’audit exigé est celui de la première vague, le pilote quand il y en a un.
            State::Verified if self.rule.audit && self.wave == 0 && !line.aside => {
                passage::audit(&line.read.audit, line.read.recent)
            }
            State::Verified => (Found::Ok, "Version conforme"),
            _ if line.aside => (Found::Aside, "Laissé de côté"),
            State::Failed if line.hold => (Found::Error, "Deux échecs, à relire avant un nouvel essai"),
            State::Failed => (Found::Error, "Échec"),
            State::Blocked if line.read.error.is_some() => (Found::Error, "Installation en erreur dans WAPT"),
            State::Blocked => (Found::Error, "Version ou état à examiner"),
            State::Unknown => (Found::Unknown, "Issue inconnue"),
            State::Accepted if line.queued => (Found::Pending, "Tâche vue dans la file du poste"),
            State::Accepted => (Found::Pending, "En cours"),
            State::Skipped if line.fails > 0 => (Found::Pending, "À reprendre"),
            State::Planned => (Found::Pending, "À consulter"),
            _ => (Found::Pending, "À envoyer"),
        }
    }
    fn verdict(&self) -> Verdict {
        let rows = (0..self.states.len()).map(|i| self.found(i).0).collect::<Vec<_>>();
        passage::verdict(&rows, self.rule.limit)
    }

    fn can_prepare(&self) -> bool {
        self.valid()
            && self.inspected
            && !self.halted
            && self.verdict() == Verdict::Wait
            && (0..self.states.len()).any(|i| self.free(i))
            && self.states.iter().zip(&self.lines).all(|(s, l)| {
                l.aside || !matches!(s, State::Accepted | State::Unknown | State::Planned)
            })
    }
    /// Un échec prouvé, jamais une issue inconnue. Sa ligne WAPT compte aussi quand
    /// l’échec date d’avant la campagne.
    fn failed(&self, place: usize) -> bool {
        self.states[place] == State::Failed
            || self.states[place] == State::Blocked && self.lines[place].read.error.is_some()
    }

    pub(super) fn view(&self) -> Value {
        let wave_count = self.plan["waves"].as_array().map_or(0, Vec::len);
        let places = |keep: &dyn Fn(usize) -> bool| (0..self.states.len()).filter(|i| keep(*i)).collect::<Vec<_>>();
        let rows = (0..self.states.len()).map(|i| {
            let ((found, text), read) = (self.found(i), &self.lines[i].read);
            json!({"found":found.code(),"text":text,"version":read.version,"audit":read.audit,"recent":read.recent})
        });
        json!({"id":self.id,"wave":self.wave,"package":self.package,"verified":self.verified,
            "states":self.states.iter().map(|s| s.code()).collect::<Vec<_>>(),
            "rows":rows.collect::<Vec<_>>(),
            "accepted":self.accepted(),
            "ready":places(&|i| self.free(i)),
            "retry":places(&|i| self.inspected && self.failed(i) && !self.lines[i].hold),
            "verdict":if self.inspected { self.verdict().code() } else { "" },
            "halted":self.halted,"audit":self.rule.audit && self.wave == 0,"window":self.rule.view(),"kept":self.kept,
            "complete":wave_count>0 && self.wave==wave_count,
            "canRead":self.valid(),"canPrepare":self.can_prepare()})
    }

    pub(super) fn preview(&self) -> Value {
        let mut data = self.plan.clone();
        let total = self.total();
        data["requests"] = json!(total * self.packages.len());
        data["packages"] = shown(&self.packages);
        data["expires"] = json!(self.expires.saturating_duration_since(Instant::now()).as_secs());
        data["step"] = self.view();
        data
    }
    fn accepted(&self) -> Vec<usize> {
        (0..self.lines.len()).filter(|i| self.lines[*i].accepted).collect()
    }
    fn total(&self) -> usize {
        let waves = self.plan["waves"].as_array().into_iter().flatten();
        waves.map(|w| w["indices"].as_array().map_or(0, Vec::len)).sum()
    }

    pub(super) fn check(&self, req: &Value, revision: u64) -> Result<(), String> {
        if !self.valid()
            || req["id"] != self.id
            || req["wave"] != self.wave
            || req["package"] != self.package
            || req["revision"] != revision
            || self.plan["revision"] != revision
            || req["indices"] != self.scope
        {
            return Err(CHANGED.into());
        }
        Ok(())
    }

    pub(super) fn validate_catalog(&self, rows: &[Value]) -> Result<(), String> {
        if project(&self.names, rows)? != self.packages {
            return Err(CHANGED.into());
        }
        Ok(())
    }

    pub(super) fn name(&self) -> &str {
        &self.names[self.package]
    }

    // L'absence de ligne ne prouve ni échec ni réussite. Après émission, seul
    // un relevé positif pour ce couple UUID/paquet peut lever le blocage.
    fn observations(&self, hosts: &[Value], rows: &[Value]) -> Result<Vec<(State, Reading)>, String> {
        let mut by_id = HashMap::new();
        for row in rows {
            let uid = holder(row, &["host_id", "host_uuid"])?;
            if uid.is_empty() || field(row, &["package", "package_name"])? != self.name() {
                return Err(BAD.into());
            }
            by_id
                .entry(uid.to_ascii_lowercase())
                .and_modify(|v| *v = None)
                .or_insert(Some(row));
        }
        let version = string(&self.packages[self.package]["variants"][0]["version"]);
        self.indices()
            .iter()
            .zip(self.states.iter().zip(&self.lines))
            .map(|(index, (&previous, line))| {
                let host = &hosts[index.as_u64().ok_or(BAD)? as usize];
                let (uid, name, fqdn) = deploy::identity(host)?;
                let row = by_id.get(&uid.to_ascii_lowercase()).copied();
                let mut read = Reading::default();
                let known = match row {
                    Some(None) => false,
                    None => true,
                    Some(Some(r)) => {
                        let pc = field(r, &["host_computer_name", "computer_name"])?;
                        let dns = field(r, &["host_computer_fqdn", "computer_fqdn"])?;
                        let consistent = (pc.is_empty()
                            || pc.eq_ignore_ascii_case(name)
                            || pc.eq_ignore_ascii_case(fqdn.split('.').next().unwrap_or("")))
                            && (dns.is_empty()
                                || dns.trim_end_matches('.').eq_ignore_ascii_case(fqdn));
                        if consistent {
                            read = Reading::of(r)?;
                        }
                        let ok = consistent
                            && r["install_status"] == "OK"
                            && field(r, &["install_status", "package_status", "status"])? == "OK";
                        if ok && read.version == version {
                            return Ok((State::Verified, read));
                        }
                        // Une version plus ancienne, installée sans erreur, est ce que la
                        // campagne remplace. Une version illisible ou plus récente s’examine.
                        use crate::depot::Version;
                        ok && Version::read(&read.version)
                            .zip(Version::read(version))
                            .is_some_and(|(there, wanted)| there < wanted)
                            // La même erreur, déjà examinée, ne parle pas du prochain essai.
                            || read.error.is_some() && read.error == line.seen
                    }
                };
                let refused = read.error.is_some() && read.error != line.seen;
                Ok((
                    match previous {
                        State::Accepted if refused => State::Failed,
                        // Acceptée avant la fermeture : l’erreur lue depuis est bien la sienne.
                        State::Planned | State::Unknown if refused && line.resumed => State::Failed,
                        State::Accepted | State::Failed | State::Unknown => previous,
                        State::Verified => State::Unknown,
                        State::Skipped if known => State::Skipped,
                        _ if known => State::Ready,
                        _ => State::Blocked,
                    },
                    read,
                ))
            })
            .collect()
    }

    fn host<'a>(&self, hosts: &'a [Value], place: usize) -> &'a Value {
        &hosts[self.indices()[place].as_u64().unwrap() as usize]
    }
    pub(super) fn keys(&self, hosts: &[Value], server: &str, user: &str) -> Vec<String> {
        (0..self.states.len())
            .map(|i| super::receipts::key(server, user, string(&self.host(hosts, i)["uuid"]), self.name()))
            .collect()
    }
    /// États à réserver avant l’envoi. Une ligne laissée de côté n’y entre pas.
    pub(super) fn states(&self) -> Vec<State> {
        let state = |(s, l): (&State, &Line)| if l.aside && s.eligible() { State::Blocked } else { *s };
        self.states.iter().zip(&self.lines).map(state).collect()
    }

    pub(super) fn inspect(
        &mut self,
        hosts: &[Value],
        rows: &[Value],
        keys: &[String],
    ) -> Result<Value, String> {
        self.inspected = false;
        let (mut states, reads): (Vec<_>, Vec<_>) = self.observations(hosts, rows)?.into_iter().unzip();
        super::receipts::review(keys, &mut states)?;
        for (i, (state, read)) in states.iter().zip(reads).enumerate() {
            let (line, before) = (&mut self.lines[i], self.states[i]);
            line.read = read;
            if *state == State::Failed {
                // La relecture qui découvre le deuxième échec ne l’a pas encore fait examiner.
                line.fails += u8::from(before != State::Failed);
                line.hold = before != State::Failed && line.fails > 1;
            }
        }
        self.states = states;
        self.inspected = true;
        self.pass()
    }
    /// Passer à l’étape suivante si rien ne la retient. La vue garde l’étape close.
    fn pass(&mut self) -> Result<Value, String> {
        if self.halted || self.verdict() != Verdict::Go {
            return Ok(self.view());
        }
        let closed = self.view();
        self.earlier.insert((self.wave, self.package), self.accepted());
        self.verified += self.states.iter().filter(|s| **s == State::Verified).count();
        self.package += 1;
        if self.package == self.names.len() {
            self.package = 0;
            self.wave += 1;
        }
        self.reset();
        let mut view = self.view();
        view["closed"] = closed;
        Ok(view)
    }

    /// « Poursuivre » laisse de côté les lignes en échec ou inconnues de cette lecture.
    /// Un nouvel échec redemande une décision. Rien n’est envoyé.
    pub(super) fn decide(&mut self, go: bool) -> Result<Value, String> {
        if !self.inspected || !self.halted && self.verdict() != Verdict::Decide {
            return Err(WAIT.into());
        }
        let mut count = 0;
        for i in 0..self.states.len() {
            if matches!(self.found(i).0, Found::Error | Found::Unknown) {
                self.lines[i].aside |= go;
                count += 1;
            }
        }
        self.halted = !go;
        let mut view = self.pass()?;
        view["count"] = json!(count);
        Ok(view)
    }

    /// Un échec examiné redevient « non envoyé », poste par poste. Son reçu part avec lui.
    pub(super) fn retry(&mut self, hosts: &[Value], uuid: &str, keys: &[String]) -> Result<Value, String> {
        let place = (0..self.states.len())
            .find(|i| string(&self.host(hosts, *i)["uuid"]).eq_ignore_ascii_case(uuid))
            .filter(|_| self.inspected && !uuid.is_empty())
            .ok_or(WAIT)?;
        if !self.failed(place) {
            return Err("Seul un échec relu dans WAPT se reprend. Une issue inconnue attend sa preuve.".into());
        }
        if self.lines[place].hold {
            return Err("Deux échecs sur ce poste. Relisez les états WAPT avant un nouvel essai.".into());
        }
        super::receipts::forget(&keys[place])?;
        let line = &mut self.lines[place];
        line.fails = line.fails.max(1);
        (line.aside, line.resumed, line.seen) = (false, false, line.read.error.clone());
        self.states[place] = State::Skipped;
        Ok(self.view())
    }

    /// Postes à l’issue inconnue, vingt au plus par relecture.
    pub(super) fn doubts(&self, hosts: &[Value]) -> Vec<(usize, String)> {
        (0..self.states.len())
            .filter(|i| self.states[*i] == State::Unknown)
            .take(20)
            .map(|i| (i, string(&self.host(hosts, i)["uuid"]).to_owned()))
            .collect()
    }
    /// La file du poste montre la tâche : la demande est arrivée. L’installation reste à prouver.
    pub(super) fn arrived(&mut self, place: usize) {
        self.states[place] = State::Accepted;
        let line = &mut self.lines[place];
        (line.accepted, line.queued) = (true, true);
    }

    pub(super) fn prepare(&self, hosts: &[Value], rows: &[Value]) -> Result<deploy::Plan, String> {
        self.rule.allowed()?;
        if !self.can_prepare() {
            return Err(WAIT.into());
        }
        let now = self.observations(hosts, rows)?;
        if !now.iter().map(|(state, _)| state).eq(&self.states) {
            return Err(WAIT.into());
        }
        let ids = (0..self.states.len())
            .filter(|i| self.free(*i))
            .map(|i| &self.host(hosts, i)["uuid"])
            .collect::<Vec<_>>();
        deploy::plan(
            &json!({"op":"install","uuids":ids,"package":self.name()}),
            hosts,
        )
    }

    pub(super) fn record(&mut self, hosts: &[Value], result: &Value) {
        self.inspected = false;
        let mut rows = result["rows"].as_array().into_iter().flatten();
        for i in 0..self.states.len() {
            if !self.free(i) {
                continue;
            }
            let uid = &self.host(hosts, i)["uuid"];
            let row = rows.next().filter(|r| r["uuid"] == *uid);
            let state = match row.map(|r| string(&r["status"])) {
                Some("sent") => State::Accepted,
                // Contrôle refusé avant toute commande d’envoi, donc non-envoi certain.
                Some("failed") if row.is_some_and(|r| r["emitted"] == false) => State::Skipped,
                Some("failed") => State::Failed,
                Some("skipped") => State::Skipped,
                _ => State::Unknown,
            };
            let line = &mut self.lines[i];
            line.accepted |= state == State::Accepted;
            (line.queued, line.resumed) = (false, false);
            if state == State::Failed {
                line.fails += 1;
                line.hold = line.fails > 1;
            }
            self.states[i] = state;
        }
    }

    /// Empreinte de ce qui a été simulé : versions du dépôt, vagues et identités dans
    /// l’ordre, réglages. Elle seule autorise à retrouver l’étape où l’on était.
    fn signature(&self, hosts: &[Value]) -> String {
        use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
        let waves = self.plan["waves"].as_array().into_iter().flatten().map(|w| {
            let ids = w["indices"].as_array().into_iter().flatten();
            ids.map(|i| string(&hosts[i.as_u64().unwrap_or(0) as usize]["uuid"]).to_lowercase()).collect::<Vec<_>>()
        });
        let all = json!([self.packages, waves.collect::<Vec<_>>(), self.settings]).to_string();
        URL_SAFE_NO_PAD.encode(ring::digest::digest(&ring::digest::SHA256, all.as_bytes()))
    }
    /// Ce que ce PC garde : panier, réglages, identités et avancement. Aucun jeton, aucune
    /// demande préparée.
    pub(super) fn keep(&self, hosts: &[Value]) -> Value {
        let mut accepted = self.earlier.iter().filter(|(k, _)| **k < (self.wave, self.package))
            .map(|(k, v)| (*k, v.clone())).collect::<std::collections::BTreeMap<_, _>>();
        accepted.insert((self.wave, self.package), self.accepted());
        accepted.retain(|_, places| !places.is_empty());
        let open = self.states.iter().zip(&self.lines).map(|(s, l)| {
            let sent = l.resumed || l.accepted && matches!(s, State::Accepted | State::Failed);
            // La relecture qui retrouvera cet échec le comptera de nouveau.
            sent.then(|| json!([l.seen, l.fails.saturating_sub(u8::from(*s == State::Failed))]))
        });
        let waves = self.plan["waves"].as_array();
        let ids = self.scope.as_array().into_iter().flatten().map(|i| {
            let h = &hosts[i.as_u64().unwrap_or(0) as usize];
            json!([h["uuid"], h["name"], h["fqdn"]])
        });
        json!({"v":1,"packages":self.names,"settings":self.settings,"hosts":ids.collect::<Vec<_>>(),
            "signature":self.signature(hosts),"wave":self.wave,"package":self.package,"waves":waves.map_or(0, Vec::len),
            "title":self.plan["waves"][self.wave]["title"],"verified":self.verified,"requests":self.total() * self.names.len(),
            "open":open.collect::<Vec<_>>(),
            "accepted":accepted.into_iter().map(|((w, p), l)| json!([w, p, l])).collect::<Vec<_>>()})
    }
    /// Reprendre une campagne gardée. L’avancement ne revient que si rien n’a changé, et
    /// chaque étape se relit : seule une preuve de WAPT fait avancer.
    pub(super) fn resume(&mut self, kept: &Value, hosts: &[Value]) -> Value {
        self.kept = true;
        let same = kept["signature"] == self.signature(hosts);
        if same {
            for step in kept["accepted"].as_array().into_iter().flatten() {
                let n = |v: &Value| v.as_u64().map(|n| n as usize);
                if let (Some(w), Some(p)) = (n(&step[0]), n(&step[1])) {
                    let places = step[2].as_array().into_iter().flatten().filter_map(n).collect();
                    self.earlier.insert((w, p), places);
                }
            }
            let lines = kept["open"].as_array().into_iter().flatten().map(|l| Line {
                resumed: l.is_array(),
                seen: l[0].as_str().map(String::from),
                fails: l[1].as_u64().unwrap_or(0).min(9) as u8,
                ..Line::default()
            });
            if let (Some(w), Some(p)) = (kept["wave"].as_u64(), kept["package"].as_u64()) {
                self.open = Some(((w as usize, p as usize), lines.collect()));
            }
            self.reset();
        }
        json!({"same":same,"wave":kept["wave"],"package":kept["package"]})
    }
    pub(super) fn complete(&self) -> bool {
        self.plan["waves"].as_array().is_some_and(|w| !w.is_empty() && self.wave == w.len())
    }
}
impl Reading {
    fn of(row: &Value) -> Result<Self, String> {
        let installed = field(row, &["install_date", "install_date_on"])?;
        let version = field(row, &["version", "package_version", "installed_version"])?;
        // Les deux dates viennent du même poste : aucune comparaison avec l’heure de ce PC.
        let date = |s: &str| moment(s).map(|(first, _)| first);
        let audited = date(field(row, &["last_audit_on"])?);
        Ok(Self {
            version: version.into(),
            audit: field(row, &["last_audit_status"])?.to_uppercase(),
            recent: audited.zip(date(installed)).map(|(a, i)| a >= i),
            error: (row["install_status"] == "ERROR").then(|| format!("{installed} {version}")),
        })
    }
}
/// Première et dernière heures que ce texte peut désigner. Sans fuseau écrit,
/// c’est l’heure universelle ou l’heure locale.
pub(super) fn moment(text: &str) -> Option<(i128, i128)> {
    use time::{format_description::well_known::Iso8601, OffsetDateTime, PrimitiveDateTime};
    let text = text.trim().replacen(' ', "T", 1);
    if let Ok(t) = OffsetDateTime::parse(&text, &Iso8601::DEFAULT) {
        return Some((t.unix_timestamp_nanos(), t.unix_timestamp_nanos()));
    }
    let t = PrimitiveDateTime::parse(&text, &Iso8601::DEFAULT).ok()?;
    let local = time::UtcOffset::current_local_offset().unwrap_or(time::UtcOffset::UTC);
    let (a, b) = (t.assume_utc(), t.assume_offset(local));
    Some((a.min(b).unix_timestamp_nanos(), a.max(b).unix_timestamp_nanos()))
}

#[cfg(test)]
mod tests {
    use super::*;
    impl Campaign {
        fn inspect_test(&mut self, hosts: &[Value], rows: &[Value]) -> Result<Value, String> {
            self.inspect(hosts, rows, &self.keys(hosts, "one", "reader"))
        }
    }
    fn hosts() -> Vec<Value> {
        (0..5)
            .map(|i| {
                json!({
                    "uuid":format!("A0000000-0000-4000-8000-{i:012}"),
                    "name":format!("PC-{i}"),"fqdn":format!("pc-{i}.example.invalid"),
                    "reachable":i!=4
                })
            })
            .collect()
    }
    fn request() -> Value {
        json!({"indices":[0,1,2,3,4],"revision":9,"pilot":3,"size":2,"online":true,"mode":"order",
            "packages":["outil-a","outil-b"],"wave":0,"package":0,"id":"test"})
    }
    fn catalog() -> Vec<Value> {
        vec![
            json!({"package":"outil-a","version":"2.1-1","architecture":"all","maturity":"DEV","ignored":"PRIVE-FICTIF"}),
            json!({"package":"outil-b","version":"3.1-1","architecture":"x64","depends":"outil-a"}),
        ]
    }
    fn proof(index: usize, package: usize) -> Value {
        let p = &catalog()[package];
        json!({"host_id":hosts()[index]["uuid"],"package":p["package"],"version":p["version"],"install_status":"OK"})
    }
    fn create() -> Campaign {
        Campaign::create(&request(), &hosts(), 9, "test".into(), || Ok(catalog())).unwrap()
    }

    /// Un paquet dont une dépendance manque au dépôt arrête la simulation, avec sa cause.
    #[test]
    fn la_simulation_refuse_un_paquet_bloque() {
        let read = |depends: &str| {
            let rows = vec![
                json!({"package":"outil-a","version":"2.1-1","architecture":"all","maturity":"PROD","depends":depends}),
                json!({"package":"outil-b","version":"3.1-1","architecture":"all","maturity":"PROD"}),
            ];
            let list = project(&["outil-a".into(), "outil-b".into()], &rows).unwrap();
            [0, 1].map(|i| string(&list[i]["reason"]).to_owned())
        };
        assert_eq!(read("outil-b"), ["", ""]);
        let [refused, other] = read("outil-absent");
        assert!(refused.contains("outil-absent"), "{refused}");
        assert_eq!(other, "");
    }
    #[test]
    fn preflight_rejects_unsafe_requests_before_read() {
        for names in [
            json!([]),
            json!(["outil", "OUTIL"]),
            json!(["x,y"]),
            json!(["-x"]),
            json!((0..13).map(|n| format!("p{n}")).collect::<Vec<_>>()),
        ] {
            let mut r = request();
            r["packages"] = names;
            assert!(Campaign::create(&r, &hosts(), 9, "test".into(), || panic!()).is_err());
        }
        let mut c = create();
        assert!(c.check(&request(), 9).is_ok());
        assert!(c.check(&request(), 8).is_err());
        for (k, v) in [
            ("id", json!("ancien")),
            ("package", json!(1)),
            ("wave", json!(1)),
            ("indices", json!([0, 2])),
        ] {
            let mut r = request();
            r[k] = v;
            assert!(c.check(&r, 9).is_err());
        }
        // Un agent de CI peut avoir démarré il y a moins de huit heures.
        c.expires = Instant::now();
        assert!(c.check(&request(), 9).is_err());
    }

    #[test]
    fn les_colonnes_de_wapt_2_7_verifient_aussi_une_etape() {
        let h = hosts();
        let ligne = |i: usize, host: &Value| {
            let mut row = proof(i, 0);
            row.as_object_mut().unwrap().remove("host_id");
            row["host"] = host.clone();
            row
        };
        let mut c = create();
        let vue = c.inspect_test(&h, &[ligne(0, &h[0]["uuid"])]).unwrap();
        assert_eq!(vue["states"][0], "verified");
        // Un nom à la place de l’UUID ne prouve rien : la relecture s’arrête.
        assert!(create().inspect_test(&h, &[ligne(0, &h[0]["name"])]).is_err());
    }

    #[test]
    fn catalog_conflicts_ambiguity_and_revision() {
        let c = create();
        let data = c.preview();
        assert_eq!(data["requests"], 8);
        assert_eq!(data["offline"], json!([4]));
        assert_eq!(data["packages"][1]["variants"][0]["depends"], "outil-a");
        assert!(!data.to_string().contains("PRIVE-FICTIF"));
        let mut revised = catalog();
        revised[0]["version"] = json!("2.1-2");
        assert!(c.validate_catalog(&revised).is_err());
        let mut duplicated = catalog();
        duplicated.push(catalog()[0].clone());
        let mut incompatible = catalog();
        incompatible[0]["conflicts"] = json!("autre, OUTIL-b (>= 1.0)");
        for rows in [vec![], duplicated, incompatible] {
            let rejected =
                Campaign::create(&request(), &hosts(), 9, "test".into(), || Ok(rows)).unwrap();
            assert!(!rejected.valid());
            assert!(rejected.check(&request(), 9).is_err());
        }
    }

    #[test]
    fn une_dependance_absente_bloque_et_son_changement_se_voit() {
        let with = |depends: &str, extra: Option<Value>| {
            let mut rows = catalog();
            rows[1]["depends"] = json!(depends);
            rows.extend(extra);
            rows
        };
        let create = |rows: Vec<Value>| Campaign::create(&request(), &hosts(), 9, "test".into(), || Ok(rows)).unwrap();
        let missing = create(with("outil-a,socle-absent", None));
        assert!(!missing.valid());
        assert_eq!(missing.preview()["packages"][1]["reason"], "Dépendance absente du dépôt : socle-absent.");
        // La version de ce que l’agent ajoutera fait partie de l’accord.
        let library = |version: &str| Some(json!({"package":"socle","version":version,"architecture":"all"}));
        let c = create(with("socle", library("1.0-1")));
        assert!(c.valid());
        assert_eq!(c.preview()["packages"][1]["adds"], json!([{"name":"socle","version":"1.0-1"}]));
        assert!(c.validate_catalog(&with("socle", library("1.0-1"))).is_ok());
        assert!(c.validate_catalog(&with("socle", library("1.1-1"))).is_err());
        assert!(c.preview()["expires"].as_u64().is_some_and(|s| (28_000..=28_800).contains(&s)));
    }

    #[test]
    fn un_poste_mis_de_cote_n_entre_dans_aucune_vague() {
        let mut h = hosts();
        h[1]["aside"] = json!("Direction");
        let c = Campaign::create(&request(), &h, 9, "test".into(), || Ok(catalog())).unwrap();
        let data = c.preview();
        assert_eq!(data["aside"], json!([1]));
        assert!(!data["waves"].to_string().contains("[0,1"));
        assert_eq!(data["requests"], 6);
    }

    #[test]
    fn no_repetition_after_timeout_or_partial_stop() {
        let mut c = create();
        let h = hosts();
        assert!(c.prepare(&h, &[]).is_err());
        c.inspect_test(&h, &[]).unwrap();
        assert_eq!(c.prepare(&h, &[]).unwrap().preview()["count"], 3);
        assert!(c.prepare(&h, &[proof(1, 0)]).is_err());
        c.record(
            &h,
            &json!({"rows":[{"uuid":h[0]["uuid"],"status":"sent"},
            {"uuid":h[1]["uuid"],"status":"unknown"},{"uuid":h[2]["uuid"],"status":"skipped"}]}),
        );
        assert_eq!(c.view()["states"], json!(["sent", "unknown", "skipped"]));
        assert!(c.prepare(&h, &[]).is_err());
        c.inspect_test(&h, &[proof(0, 0)]).unwrap();
        assert!(!c.can_prepare());
        let verified = [proof(0, 0), proof(1, 0)];
        c.inspect_test(&h, &verified).unwrap();
        let resume = c.prepare(&h, &verified).unwrap().preview();
        assert_eq!(resume["count"], 1);
        assert_eq!(resume["targets"][0]["uuid"], h[2]["uuid"]);
        c.inspect_test(&h, &[proof(0, 0), proof(1, 0), proof(2, 0)])
            .unwrap();
        assert_eq!((c.wave, c.package, c.verified), (0, 1, 3));
        assert!(c.check(&request(), 9).is_err());
        c.inspect_test(&h, &[proof(0, 1), proof(1, 1), proof(2, 1)])
            .unwrap();
        assert_eq!((c.wave, c.package, c.verified), (1, 0, 6));
        for n in 0..=1 {
            c.inspect_test(&h, &[proof(3, n)]).unwrap();
        }
        assert_eq!(c.view()["complete"], true);
        assert_eq!(c.verified, 8);
        assert!(!c.can_prepare());
    }

    #[test]
    fn reported_install_error_is_not_left_as_accepted() {
        let mut c = create();
        let h = hosts();
        c.inspect_test(&h, &[]).unwrap();
        c.record(
            &h,
            &json!({"rows":(0..3).map(|i| json!({"uuid":h[i]["uuid"],"status":"sent"})).collect::<Vec<_>>()}),
        );
        let mut refused = proof(1, 0);
        refused["install_status"] = json!("ERROR");
        let view = c.inspect_test(&h, &[proof(0, 0), refused]).unwrap();
        assert_eq!(view["states"], json!(["verified", "failed", "sent"]));
    }

    #[test]
    fn no_verification_from_ambiguous_evidence() {
        let h = hosts();
        let mut c = create();
        for (field, wrong) in [
            ("computer_fqdn", "pc-0.other.invalid"),
            ("install_status", "RUNNING"),
            ("version", "2.1-2"),
            ("version", "récente"),
            ("computer_name", "PC-4"),
        ] {
            let mut row = proof(0, 0);
            row[field] = json!(wrong);
            c.inspect_test(&h, &[row]).unwrap();
            assert_eq!(c.states[0], State::Blocked);
            assert!(!c.can_prepare());
        }
        c.inspect_test(&h, &[proof(0, 0), proof(0, 0)]).unwrap();
        assert_eq!(c.states[0], State::Blocked);
        assert!(c.inspect_test(&h, &[proof(0, 1)]).is_err());
        assert!(c
            .inspect_test(&h, &[json!({"install_status":"OK","package":"outil-a"})])
            .is_err());
        assert!(!c.can_prepare());
    }
    fn error(index: usize, date: &str) -> Value {
        let mut row = proof(index, 0);
        row["install_status"] = json!("ERROR");
        row["install_date"] = json!(date);
        row
    }
    fn sent(h: &[Value], statuses: &[(usize, &str)]) -> Value {
        json!({"rows":statuses.iter().map(|(i, s)| json!({"uuid":h[*i]["uuid"],"status":s})).collect::<Vec<_>>()})
    }
    fn with(rule: Value) -> Campaign {
        let mut input = request();
        input["rule"] = rule;
        Campaign::create(&input, &hosts(), 9, "test".into(), || Ok(catalog())).unwrap()
    }

    #[test]
    fn une_version_plus_ancienne_se_met_a_jour() {
        let (mut c, h) = (create(), hosts());
        let mut old = proof(0, 0);
        old["version"] = json!("2.0-9");
        let view = c.inspect_test(&h, &[old.clone()]).unwrap();
        assert_eq!((&view["states"][0], &view["rows"][0]["version"]), (&json!("ready"), &json!("2.0-9")));
        // Relue pareille après l’envoi, elle ne prouve toujours rien.
        c.record(&h, &sent(&h, &[(0, "sent"), (1, "sent"), (2, "sent")]));
        assert_eq!(c.inspect_test(&h, &[old]).unwrap()["states"][0], "sent");
    }

    #[test]
    fn un_echec_demande_une_decision_et_l_inconnu_ne_se_renvoie_jamais() {
        let (mut c, h) = (create(), hosts());
        assert!(c.decide(true).is_err(), "Rien n’a été relu");
        c.inspect_test(&h, &[]).unwrap();
        assert!(c.decide(true).is_err(), "Aucun échec");
        c.record(&h, &sent(&h, &[(0, "failed"), (1, "unknown"), (2, "skipped")]));
        let view = c.inspect_test(&h, &[]).unwrap();
        assert_eq!((&view["verdict"], &view["canPrepare"], &view["retry"]), (&json!("decide"), &json!(false), &json!([0])));
        assert!(c.prepare(&h, &[]).is_err());
        let keys = c.keys(&h, "one", "reader");
        let uid = |i: usize| h[i]["uuid"].as_str().unwrap();
        for i in [1, 2] {
            assert!(c.retry(&h, uid(i), &keys).is_err(), "Inconnu ou pas parti");
        }
        // S’arrêter bloque même la suite permise. Poursuivre reste possible ensuite.
        let view = c.decide(false).unwrap();
        assert_eq!((&view["halted"], &view["count"], &view["canPrepare"]), (&json!(true), &json!(2), &json!(false)));
        let view = c.decide(true).unwrap();
        assert_eq!((&view["verdict"], &view["canPrepare"], &view["ready"]), (&json!("wait"), &json!(true), &json!([2])));
        // Seul le poste non envoyé part. Les deux autres restent de côté.
        let plan = c.prepare(&h, &[]).unwrap().preview();
        assert_eq!((&plan["count"], &plan["targets"][0]["uuid"]), (&json!(1), &h[2]["uuid"]));
        c.record(&h, &sent(&h, &[(2, "sent")]));
        let view = c.inspect_test(&h, &[proof(2, 0)]).unwrap();
        assert_eq!((&view["package"], &view["closed"]["states"]), (&json!(1), &json!(["failed", "unknown", "verified"])));
        assert_eq!((&view["closed"]["accepted"], c.verified), (&json!([2]), 1));
    }

    #[test]
    fn un_echec_se_reprend_apres_examen_et_deux_echecs_attendent_une_relecture() {
        let (mut c, h) = (create(), hosts());
        let keys = c.keys(&h, "one", "reader");
        let uid = h[0]["uuid"].as_str().unwrap();
        // Une erreur d’avant la campagne se reprend aussi, une fois examinée.
        let first = [error(0, "2026-12-01T08:00:00"), proof(1, 0), proof(2, 0)];
        let view = c.inspect_test(&h, &first).unwrap();
        assert_eq!((&view["states"][0], &view["retry"]), (&json!("blocked"), &json!([0])));
        assert_eq!(c.retry(&h, uid, &keys).unwrap()["canPrepare"], true);
        assert_eq!(c.prepare(&h, &first).unwrap().preview()["count"], 1);
        super::super::receipts::reserve(&keys, &c.states()).unwrap();
        c.record(&h, &sent(&h, &[(0, "sent")]));
        // L’ancienne ligne d’erreur ne vaut pas un échec de ce nouvel essai.
        assert_eq!(c.inspect_test(&h, &first).unwrap()["states"][0], "sent");
        let second = [error(0, "2026-12-02T08:00:00"), proof(1, 0), proof(2, 0)];
        let view = c.inspect_test(&h, &second).unwrap();
        assert_eq!((&view["states"][0], &view["retry"]), (&json!("failed"), &json!([])));
        assert!(c.retry(&h, uid, &keys).unwrap_err().starts_with("Deux échecs"));
        assert!(super::super::receipts::unresolved(keys.iter().cloned()).unwrap());
        assert_eq!(c.inspect_test(&h, &second).unwrap()["retry"], json!([0]));
        c.retry(&h, uid, &keys).unwrap();
        assert!(!super::super::receipts::unresolved(keys.into_iter()).unwrap());
    }

    #[test]
    fn le_seuil_et_l_audit_du_pilote_retiennent_la_vague_suivante() {
        let h = hosts();
        let audited = |i: usize, status: &str, on: &str| {
            let mut row = proof(i, 0);
            row["install_date"] = json!("2026-12-31T10:00:00");
            row["last_audit_status"] = json!(status);
            row["last_audit_on"] = json!(on);
            row
        };
        let late = "2026-12-31T10:05:00";
        let mut c = with(json!({"audit":true,"limit":0}));
        // Version conforme partout, audit d’avant l’installation : le pilote attend.
        let view = c.inspect_test(&h, &[audited(0, "OK", late), audited(1, "OK", "2026-12-30T10:00:00"), proof(2, 0)]).unwrap();
        assert_eq!((&view["package"], &view["verdict"], &view["rows"][1]["text"]), (&json!(0), &json!("wait"), &json!("Audit antérieur à l’installation")));
        let bad = [audited(0, "OK", late), audited(1, "ERROR", late), audited(2, "OK", late)];
        let view = c.inspect_test(&h, &bad).unwrap();
        assert_eq!((&view["verdict"], &view["states"]), (&json!("decide"), &json!(["verified", "verified", "verified"])));
        assert_eq!(view["retry"], json!([]), "Un audit raté ne se réinstalle pas");
        assert_eq!(c.decide(true).unwrap()["package"], 1);
        // Les vagues suivantes ne demandent que la version.
        let next = |c: &mut Campaign, rows: &[Value]| c.inspect_test(&h, rows).unwrap();
        next(&mut c, &[audited(0, "OK", late), audited(1, "OK", late), audited(2, "OK", late)].map(|mut r| {
            r["package"] = json!("outil-b");
            r["version"] = json!("3.1-1");
            r
        }));
        assert_eq!((c.wave, c.package), (1, 0));
        assert_eq!(next(&mut c, &[proof(3, 0)])["package"], 1);
        // Un échec sur trois passe sous un seuil de 34 %, pas sous 33 %.
        for (limit, package) in [(34, 1), (33, 0)] {
            let mut c = with(json!({"audit":false,"limit":limit}));
            let view = c.inspect_test(&h, &[error(0, "2026-12-31"), proof(1, 0), proof(2, 0)]).unwrap();
            assert_eq!(view["package"], package, "{limit}");
        }
        let mut wrong = request();
        wrong["rule"] = json!({"audit":true,"limit":80});
        assert!(Campaign::create(&wrong, &h, 9, "test".into(), || panic!()).is_err());
    }

    #[test]
    fn hors_plage_rien_ne_se_prepare() {
        let h = hosts();
        // Un seul jour choisi, dans trois jours : fermé quelle que soit l’heure de l’essai.
        let day = (crate::clock::utc() + time::Duration::days(3)).weekday().number_from_monday();
        let mut c = with(json!({"audit":false,"limit":0,"window":{"from":"10:00","to":"11:00","days":[day]}}));
        let view = c.inspect_test(&h, &[]).unwrap();
        assert_eq!((&view["window"]["open"], &view["canPrepare"]), (&json!(false), &json!(true)));
        assert!(c.prepare(&h, &[]).err().unwrap().starts_with("Hors plage horaire"));
    }

    #[test]
    fn une_campagne_gardee_ne_retrouve_son_etape_que_si_rien_n_a_change() {
        let h = hosts();
        let mut c = create();
        c.inspect_test(&h, &[]).unwrap();
        c.record(&h, &sent(&h, &[(0, "sent"), (1, "sent"), (2, "sent")]));
        c.inspect_test(&h, &[proof(0, 0), proof(1, 0), proof(2, 0)]).unwrap();
        let kept = c.keep(&h);
        assert_eq!((&kept["wave"], &kept["package"], &kept["accepted"]), (&json!(0), &json!(1), &json!([[0, 0, [0, 1, 2]]])));
        for word in ["token", "question", "test"] {
            assert!(!kept.to_string().contains(word), "{word}");
        }
        let mut again = create();
        assert_eq!(again.resume(&kept, &h)["same"], true);
        // La reprise repart de la première étape : seule la preuve relue fait avancer.
        assert_eq!((again.wave, again.package, &again.view()["accepted"]), (0, 0, &json!([0, 1, 2])));
        assert!(!again.can_prepare());
        let mut fewer = request();
        fewer["indices"] = json!([0, 1, 2, 4]);
        let mut newer = catalog();
        newer[0]["version"] = json!("2.1-2");
        for (input, rows) in [(fewer, catalog()), (request(), newer)] {
            let mut other = Campaign::create(&input, &h, 9, "test".into(), || Ok(rows)).unwrap();
            assert_eq!(other.resume(&kept, &h)["same"], false);
            assert_eq!(other.view()["accepted"], json!([]));
        }
    }

    #[test]
    fn un_echec_survenu_console_fermee_se_reconnait_a_la_reprise() {
        let h = hosts();
        let mut c = create();
        let keys = c.keys(&h, "one", "reader");
        let old = error(0, "2026-12-01T08:00:00");
        // PC-0 : erreur ancienne, examinée puis reprise. PC-1 : réponse perdue. PC-2 : acceptée.
        c.inspect(&h, &[old.clone()], &keys).unwrap();
        c.retry(&h, string(&h[0]["uuid"]), &keys).unwrap();
        super::super::receipts::reserve(&keys, &c.states()).unwrap();
        c.record(&h, &sent(&h, &[(0, "sent"), (1, "unknown"), (2, "sent")]));
        let kept = c.keep(&h);
        let reopen = || {
            let mut c = create();
            assert_eq!(c.resume(&kept, &h)["same"], true);
            c
        };
        // L’ancienne erreur ne parle pas du dernier envoi.
        let mut c = reopen();
        assert_eq!(c.inspect(&h, &[old], &keys).unwrap()["states"], json!(["unknown", "unknown", "unknown"]));
        // Une erreur neuve est la sienne si la demande avait été acceptée, jamais après une réponse perdue.
        let new = [0, 1, 2].map(|i| error(i, "2026-12-02T08:00:00"));
        for mut c in [c, reopen()] {
            let view = c.inspect(&h, &new, &keys).unwrap();
            assert_eq!(view["states"], json!(["failed", "unknown", "failed"]));
            // Le premier poste en est à son deuxième échec.
            assert_eq!(view["retry"], json!([2]));
            assert!(c.retry(&h, string(&h[1]["uuid"]), &keys).is_err());
        }
    }

    #[test]
    fn la_file_du_poste_leve_un_doute_sans_prouver_l_installation() {
        let (mut c, h) = (create(), hosts());
        c.inspect_test(&h, &[]).unwrap();
        c.record(&h, &sent(&h, &[(0, "unknown"), (1, "skipped"), (2, "skipped")]));
        c.inspect_test(&h, &[]).unwrap();
        assert_eq!(c.doubts(&h), [(0, h[0]["uuid"].as_str().unwrap().to_owned())]);
        c.arrived(0);
        let view = c.view();
        assert_eq!((&view["states"][0], &view["verdict"], &view["canPrepare"]), (&json!("sent"), &json!("wait"), &json!(false)));
        assert_eq!(view["rows"][0]["text"], "Tâche vue dans la file du poste");
    }
    #[test]
    fn partial_response_is_not_a_campaign_snapshot() {
        let mut q = crate::queries::Queries::default();
        assert!(q.campaign_rows(Some("a,b"), |_| panic!()).is_err());
        assert!(q.campaign_rows(Some("outil-a"),|path|{
            assert_eq!(path,"/api/v3/hosts_for_package?limit=10000&package=outil-a");
            Ok(json!({"http_status":200,"content":{"success":true,"total":3,"result":[proof(0,0)]}}))
        }).is_err());
    }
}
