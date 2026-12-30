//! Afficher les durées des lectures enregistrées sans reprendre les identités.
use super::*;
fn operation(m: &Value) -> &'static str {
    match field(m, "operation") {
        "deskCollect" => "Nouvelle cible",
        "deskRetry" => "Reprise après échec ou report",
        "deskRefreshStale" => "Relecture de cible périmée",
        "deskWidgetRefresh" => "Widget individuel",
        "deskWidgetRefreshAll" => "Widget expiré en lot",
        "deskProbeRun" => "Sonde individuelle",
        "deskProbeRunAll" => "Sonde en relevé complet",
        "probeDue" => "Sonde expirée en lot",
        _ => family(m),
    }
}
fn family(m: &Value) -> &'static str {
    match field(m, "family") {
        "collect" => "Collecte individuelle",
        "census" => "Relecture d’une unité",
        "scan" => "Recensement par unité",
        "widget" => "Widgets de supervision AD",
        "probe" => "Sondes en mémoire",
        _ => "Autres lectures AD",
    }
}
#[derive(Default)]
struct Stats {
    times: Vec<u64>,
    errors: usize,
    partial: usize,
    slow: usize,
}
impl Stats {
    fn add(&mut self, entry: &Value, ms: u64, threshold: u64) {
        self.times.push(ms);
        self.errors += usize::from(entry["ok"] == false);
        self.partial += usize::from(entry["partial"] == true);
        self.slow += usize::from(ms >= threshold);
    }
    fn percentiles(&mut self) -> (u64, u64, u64) {
        self.times.sort_unstable();
        let n = self.times.len();
        (
            self.times[(n - 1) / 2],
            self.times[(n * 95).div_ceil(100) - 1],
            self.times[n - 1],
        )
    }
}
pub(super) fn render(s: &mut String, doc: &Value) {
    let mut all = Stats::default();
    let threshold = campaign::cadence::slow(&doc["policy"]);
    let mut groups = BTreeMap::<_, Stats>::new();
    let mut operations = BTreeMap::<_, Stats>::new();
    let mut attention = Vec::new();
    for entry in list(doc, "measurements") {
        let Some(ms) = entry["ms"].as_u64() else {
            continue;
        };
        groups
            .entry(family(entry))
            .or_default()
            .add(entry, ms, threshold);
        operations
            .entry(operation(entry))
            .or_default()
            .add(entry, ms, threshold);
        all.add(entry, ms, threshold);
        if ms >= threshold || entry["ok"] == false || entry["partial"] == true {
            attention.push((ms, entry));
        }
    }
    if groups.is_empty() {
        return;
    }
    let (med, p95, max) = all.percentiles();
    let _=write!(s,"<h3>Temps de lecture AD · {} mesures</h3><p>Médiane {med} ms · 95ᵉ percentile {p95} ms · Maximum {max} ms</p>",all.times.len());
    table(s, groups, "Famille de lecture", threshold);
    s.push_str("<details><summary>Détailler par opération</summary>");
    table(s, operations, "Opération", threshold);
    s.push_str("</details><small>Sur les 500 mesures locales les plus récentes. Une interruption avant enregistrement peut ne pas figurer dans ce bilan. Les sondes travaillent en mémoire.</small>");
    if attention.is_empty() {
        return;
    }
    let _=write!(s,"<details><summary>Lectures lentes, partielles ou en échec · {} au total</summary><p>Les dix dernières lectures concernées</p><ol>",attention.len());
    for (ms, entry) in attention.into_iter().take(10) {
        let status = if entry["ok"] == false {
            "Échec"
        } else if entry["partial"] == true {
            "Partielle"
        } else {
            "Terminée"
        };
        let _ = write!(
            s,
            "<li>{} · {} · {status} · {ms} ms{}</li>",
            date(&entry["at"]),
            operation(entry),
            if ms >= threshold { " · lente" } else { "" }
        );
    }
    s.push_str("</ol></details>");
}
fn table(s: &mut String, groups: BTreeMap<&str, Stats>, title: &str, threshold: u64) {
    let _ = write!(
        s,
        r#"<div class="ws-scroll"><table><thead><tr><th>{title}</th><th>Mesures</th><th>Échecs</th><th>Partielles</th><th>≥ {threshold} ms</th><th>Médiane</th><th>95ᵉ percentile</th><th>Maximum</th></tr></thead><tbody>"#
    );
    for (name, mut stats) in groups {
        let (med, p95, max) = stats.percentiles();
        let _=write!(s,"<tr><td>{name}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{med} ms</td><td>{p95} ms</td><td>{max} ms</td></tr>",stats.times.len(),stats.errors,stats.partial,stats.slow);
    }
    s.push_str("</tbody></table></div>");
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn operation_view_separates_retries_and_applies_custom_threshold() {
        let mut html = String::new();
        render(
            &mut html,
            &json!({"policy":{"cadence":{"slowMs":450}},"measurements":[
                {"ms":449,"family":"collect","operation":"deskCollect","ok":true},
                {"ms":450,"family":"collect","operation":"deskRetry","ok":true},
                {"ms":10,"family":"probe","operation":"probeDue","ok":true}
            ]}),
        );
        assert!(html.contains("1 au total") && html.contains("≥ 450 ms"));
        assert!(
            html.contains("Nouvelle cible")
                && html.contains("Reprise après échec")
                && html.contains("Sonde expirée en lot")
        );
    }
    #[test]
    fn slow_and_failed_readings_are_distinct_and_no_identity_is_rendered() {
        let mut html = String::new();
        render(
            &mut html,
            &json!({"measurements":[
                {"ms":100,"family":"widget","ok":true,"partial":true,"id":"secret-test"},
                {"ms":2000,"family":"collect","ok":false},
                {"ms":1999,"family":"census","ok":true},
                {"ms":1,"family":"scan","ok":true},
                {"family":"collect","ok":false}
            ]}),
        );
        assert!(html.contains("4 mesures") && html.contains("2 au total"));
        assert!(html.contains("Partielle · 100 ms") && html.contains("Échec · 2000 ms · lente"));
        assert!(html.contains("Relecture d’une unité") && html.contains("Recensement par unité"));
        assert!(!html.contains("secret-test"));
    }
}
