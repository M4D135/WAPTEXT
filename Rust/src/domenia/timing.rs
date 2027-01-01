//! Mesures locales et anonymes. Ne jamais mémoriser les paramètres, les réponses,
//! les erreurs textuelles ou un libellé transmis par la vue.
use super::*;
use std::collections::VecDeque;
use std::time::Instant;

const MAX: usize = 256;
#[derive(Default)]
pub(super) struct Session {
    disabled: bool,
    samples: VecDeque<Sample>,
}

#[derive(Default)]
struct Sample {
    label: &'static str,
    elapsed: u64,
    calls: usize,
    waiting: u64,
    bytes: u64,
    error: bool,
    partial: bool,
}
fn label(op: &str) -> &'static str {
    match op {
        "open" => "Ouverture",
        "list" | "find" | "refresh" | "findManager" | "findMember" | "findGroup"
        | "adAccountReview" | "adGapsRead" | "adGapsHosts" => "Recherches",
        "ldapSearch" | "ldapPreview" => "Requêtes LDAP",
        "detail" | "adTimeline" => "Fiches et historique",
        "adHealth" | "adHealthCompare" | "adHealthLive" | "adDelegation" | "adFieldRead"
        | "adPolicy" | "adPolicyCompare" | "adUnitPolicy" | "adUnitCompare" | "adRecycle" | "adRecycleRead" | "lastLogons" | "lockouts" | "adChanges" => "Diagnostics",
        "accountEnable"
        | "accountUnlock"
        | "accountDisable"
        | "accountExpiry"
        | "accountForceChange"
        | "accountHarden"
        | "accountEnforceExpiry"
        | "directoryEdit"
        | "accountCreate"
        | "groupCreate"
        | "groupDelete"
        | "groupAdd"
        | "groupRemove"
        | "passwordReset"
        | "passwordChange"
        | "ouCreate"
        | "ouDelete"
        | "leafDelete"
        | "recycleRestore"
        | "groupMove"
        | "userMove" => "Interventions",
        op if op.starts_with("tree") || op == "branch" => "Arborescence",
        op if op.starts_with("deskCensus") => "Recensement",
        op if op.starts_with("desk") => "Espace local",
        op if op.starts_with("adPlan")
            || op.starts_with("adCheckpoint")
            || op == "adReviewNext" =>
        {
            "Séries"
        }
        op if op.starts_with("prepare") || op.starts_with("adRetire") || op.starts_with("departure") => "Préparations",
        _ => "Autres commandes",
    }
}

// Compter les octets UTF-8 du JSON projeté, sans allouer une deuxième réponse.
#[derive(Default)]
struct Counter(u64);
impl std::io::Write for Counter {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.0 += data.len() as u64;
        Ok(data.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Sample {
    fn observe(&mut self, req: &Value, response: &Data, micros: u64) {
        self.waiting += micros;
        self.calls += 1;
        let Ok(value) = response else {
            self.error = true;
            return;
        };
        self.error |= value["verified"] == false || value["ok"] == false;
        if matches!(
            field(req, "action"),
            "DirectoryBrowse"
                | "DirectoryMembership"
                | "DirectoryPolicy"
                | "DirectoryHealth"
                | "DirectoryLockouts"
                | "DirectoryChanges"
                | "DirectoryDelegation"
                | "DirectoryField"
        ) {
            let mut size = Counter::default();
            if serde_json::to_writer(&mut size, value).is_ok() {
                self.bytes += size.0;
            }
            self.partial |= value["partial"] == true
                || value["truncated"] == true
                || !field(value, "warning").is_empty();
        }
    }
}

pub(super) fn percentiles(samples: &mut [u64]) -> (u64, u64, u64) {
    samples.sort_unstable();
    let n = samples.len();
    (
        samples[(n - 1) / 2],
        samples[(n * 95).div_ceil(100) - 1],
        samples[n - 1],
    )
}

impl Session {
    pub(super) fn clear(&mut self) {
        self.samples.clear();
    }
    fn add(&mut self, sample: Sample) {
        if self.samples.len() == MAX {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
    }
    pub(super) fn panel(&self, out: &mut String) {
        if self.disabled {
            return;
        }
        let _ = write!(
            out,
            r#"<details class="card ad-performance"><summary>Performance de la session · {} commandes</summary><p>Sur les 256 dernières commandes annuaire. Les durées incluent les confirmations natives. L’attente cumule les appels au système et à l’annuaire. Le volume couvre les réponses de lecture au format JSON, hors stockage local et transport réseau.</p>"#,
            self.samples.len()
        );
        if !self.samples.is_empty() {
            out.push_str(&self.report(true));
            out.push_str(r#"<div class="actions"><button class="outline" data-op="adTimingsExport">Exporter les mesures</button><button class="outline" data-op="adTimingsClear">Effacer les mesures</button></div>"#);
        }
        out.push_str("</details>");
    }
    pub(super) fn report(&self, html: bool) -> String {
        let mut groups = BTreeMap::<_, Vec<&Sample>>::new();
        for row in &self.samples {
            groups.entry(row.label).or_default().push(row);
        }
        let mut out = String::new();
        let mut line = |cells: Vec<String>, header: bool| {
            if !html {
                let _ = writeln!(out, "{}", cells.join("\t"));
            } else if header {
                let _ = write!(
                    out,
                    r#"<div class="ws-scroll"><table><thead><tr><th>{}</th></tr></thead><tbody>"#,
                    cells.join("</th><th>")
                );
            } else {
                let _ = write!(out, "<tr><td>{}</td></tr>", cells.join("</td><td>"));
            }
        };
        line(
            [
                "Commandes",
                "Nombre",
                "Échecs",
                "Partielles",
                "Médiane (ms)",
                "P95 (ms)",
                "Max (ms)",
                "Appels",
                "Attente totale (ms)",
                "Lecture (octets)",
            ]
            .map(str::to_string)
            .to_vec(),
            true,
        );
        let ms = |micros: u64| format!("{:.2}", micros as f64 / 1000.);
        for (name, rows) in groups {
            let mut times = rows.iter().map(|r| r.elapsed).collect::<Vec<_>>();
            let (median, p95, max) = percentiles(&mut times);
            line(
                vec![
                    name.into(),
                    rows.len().to_string(),
                    rows.iter().filter(|r| r.error).count().to_string(),
                    rows.iter().filter(|r| r.partial).count().to_string(),
                    ms(median),
                    ms(p95),
                    ms(max),
                    rows.iter().map(|r| r.calls).sum::<usize>().to_string(),
                    ms(rows.iter().map(|r| r.waiting).sum()),
                    rows.iter().map(|r| r.bytes).sum::<u64>().to_string(),
                ],
                false,
            );
        }
        if html {
            out.push_str("</tbody></table></div>");
        }
        out
    }
}

impl State {
    pub(crate) fn measure_performance(&mut self, enabled: bool) {
        self.timings.disabled = !enabled;
        if !enabled {
            self.timings.clear();
        }
    }
    pub fn run(
        &mut self,
        input: &Value,
        hosts: &[Value],
        selected: &[usize],
        query: &mut Read,
    ) -> Data {
        let op = field(input, "op");
        if self.timings.disabled
            || matches!(
                op,
                "adTimingsClear" | "adTimingsExport" | "history" | "clear"
            )
        {
            let disabled = self.timings.disabled;
            let response = self.run_inner(input, hosts, selected, query);
            self.timings.disabled = disabled;
            return response;
        }
        let start = Instant::now();
        let mut sample = Sample {
            label: label(op),
            ..Default::default()
        };
        let result = self.run_inner(input, hosts, selected, &mut |req| {
            let wait = Instant::now();
            let response = query(req);
            sample.observe(req, &response, wait.elapsed().as_micros() as u64);
            response
        });
        sample.elapsed = start.elapsed().as_micros() as u64;
        sample.error |= result.is_err();
        self.timings.add(sample);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_aggregates_ignore_private_content_and_count_projected_bytes() {
        let mut session = Session::default();
        for _ in 0..MAX {
            session.add(Sample {
                label: "Lecture",
                ..Default::default()
            });
        }
        let mut sample = Sample {
            label: label("op-privée"),
            ..Default::default()
        };
        let v = json!({"name":"Élément privé","partial":true});
        sample.observe(&json!({"action":"DirectoryBrowse"}), &Ok(v.clone()), 10);
        let bytes = sample.bytes;
        sample.observe(&json!({"action":"DirectoryPassword"}), &Ok(v.clone()), 11);
        sample.observe(&json!({"action":"DirectoryDesk"}), &Ok(v.clone()), 12);
        sample.observe(
            &json!({"action":"DirectoryBrowse"}),
            &Err("erreur privée".into()),
            13,
        );
        assert!(sample.error && sample.partial);
        assert_eq!(
            (bytes, sample.bytes, sample.calls, sample.waiting),
            (v.to_string().len() as u64, bytes, 4, 46)
        );
        session.add(sample);
        assert_eq!(session.samples.len(), MAX);
        for html in [true, false] {
            let text = session.report(html);
            assert!(text.contains("Autres commandes") && !text.contains("privé"));
        }
        assert_eq!(
            percentiles(&mut (1..=20).rev().collect::<Vec<_>>()),
            (10, 19, 20)
        );
    }
    #[test]
    fn session_can_export_clear_and_disable_without_directory_access() {
        let mut state = State::default();
        let run = |s: &mut State, op: &str| {
            s.run(&json!({"op":op}), &[], &[], &mut |_| panic!())
                .unwrap()
        };
        run(&mut state, "open");
        assert!(field(&run(&mut state, "history"), "html").contains("adTimingsExport"));
        assert!(field(&run(&mut state, "adTimingsExport"), "export").contains("Ouverture\t1"));
        run(&mut state, "adTimingsClear");
        assert!(state.timings.samples.is_empty());
        state.measure_performance(false);
        run(&mut state, "clear");
        run(&mut state, "open");
        assert!(!field(&run(&mut state, "history"), "html").contains("ad-performance"));
        assert!(state.timings.samples.is_empty());
    }
}
