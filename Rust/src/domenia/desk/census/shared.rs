//! Fusion explicite de constats par unité. Seuls les comptes et les empreintes
//! circulent. Aucune identité ni cible ne peut être fournie par le fichier.
use super::{
    reconcile::{complete, unit_key},
    *,
};
use serde::{Deserialize, Serialize};

const FORMAT: &str = "waptext-ad-survey";
const INVALID_SURVEY: &str =
    "Relevé de synchronisation invalide. Vérifiez le format, la branche, les unités et les dates.";
const MAX_BYTES: usize = 32768;

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Observation {
    unit: String,
    content: String,
    count: u64,
    at: i64,
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Survey {
    format: String,
    version: u8,
    scope: String,
    units: Vec<Observation>,
}
impl Survey {
    fn local(snap: &Value) -> Result<Self, String> {
        let index = complete(snap)?;
        let units = index
            .units
            .into_iter()
            .zip(list(snap, "units"))
            .map(|(stamp, unit)| {
                Ok(Observation {
                    unit: stamp.unit,
                    content: stamp.content,
                    at: unit["at"].as_i64().ok_or(INVALID_SURVEY)?,
                    count: unit["count"].as_u64().ok_or(INVALID_SURVEY)?,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Self {
            format: FORMAT.into(),
            version: 1,
            scope: index.scope,
            units,
        })
    }
    fn parse(body: &str) -> Result<Self, String> {
        if body.len() > MAX_BYTES {
            return Err(INVALID_SURVEY.into());
        }
        serde_json::from_str(body).map_err(|_| INVALID_SURVEY.into())
    }
    fn validate(&self) -> Result<(), String> {
        let mut keys = BTreeSet::new();
        let limit = now() + 120;
        let hash = |s: &str| {
            s.len() == 64
                && s.bytes()
                    .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        };
        if self.format != FORMAT
            || self.version != 1
            || !hash(&self.scope)
            || !(1..=MAX_UNITS).contains(&self.units.len())
            || self.units.iter().any(|o| {
                o.at < 1
                    || o.at > limit
                    || o.count > MAX_ITEMS as u64
                    || !hash(&o.unit)
                    || !hash(&o.content)
                    || !keys.insert(&o.unit)
            })
            || !keys.contains(&self.scope)
        {
            return Err(INVALID_SURVEY.into());
        }
        Ok(())
    }
    // Une date égale ne remplace jamais l’observation qui a été faite ici.
    // Les unités restent dans l’ordre local, quelle que soit la source.
    fn combine(&mut self, incoming: Self) -> Result<(usize, usize), String> {
        self.validate()?;
        incoming.validate()?;
        if self.scope != incoming.scope || self.units.len() != incoming.units.len() {
            return Err(INVALID_SURVEY.into());
        }
        let mut by_key = incoming
            .units
            .into_iter()
            .map(|u| (u.unit.clone(), u))
            .collect::<BTreeMap<_, _>>();
        let mut wins = 0;
        let mut ties = 0;
        for current in &mut self.units {
            let other = by_key.remove(&current.unit).ok_or(INVALID_SURVEY)?;
            if other.content == current.content && other.count != current.count {
                return Err(INVALID_SURVEY.into());
            }
            if other.at > current.at {
                *current = other;
                wins += 1;
            } else if other.at == current.at && other.content != current.content {
                ties += 1;
            }
        }
        Ok((wins, ties))
    }
    fn latest(doc: &Value) -> Result<Self, String> {
        let mut merged = Self::local(&doc["snapshots"][0])?;
        merged.validate()?;
        // Un changement de racine ou de structure repart du constat local.
        if let Ok(previous) = serde_json::from_value::<Self>(doc["survey"].clone()) {
            let mut candidate = merged.clone();
            if candidate.combine(previous).is_ok() {
                merged = candidate;
            }
        }
        Ok(merged)
    }
    fn differences(&self, snap: &Value) -> Result<Vec<usize>, String> {
        let local = Self::local(snap)?;
        if local.scope != self.scope || self.units.len() != local.units.len() {
            return Err(INVALID_SURVEY.into());
        }
        let mut out = Vec::new();
        for (i, (a, b)) in local.units.iter().zip(&self.units).enumerate() {
            if a.unit != b.unit {
                return Err(INVALID_SURVEY.into());
            }
            if a.content != b.content {
                out.push(i);
            }
        }
        Ok(out)
    }
}

pub(super) fn export(doc: &Value) -> Result<String, String> {
    serde_json::to_string_pretty(&Survey::latest(doc)?).map_err(|_| INVALID_SURVEY.into())
}
pub(super) fn plan(doc: &Value, body: &str) -> Data {
    let snap = &doc["snapshots"][0];
    let mut latest = Survey::latest(doc)?;
    let (updated, ties) = latest.combine(Survey::parse(body)?)?;
    let diff = latest.differences(snap)?;
    let mut preview=format!("Fusionner le relevé privé de {} unités ?\n{updated} observations plus récentes · {ties} divergences à date égale conservées localement.\n{} unités à relire avec votre compte. Les fiches locales et leurs dates restent intactes. Aucune publication automatique.",latest.units.len(),diff.len());
    for i in diff {
        let item = &latest.units[i];
        let _ = write!(
            preview,
            "\n{} · {} objets au {}",
            field(&snap["units"][i], "dn"),
            item.count,
            date(&json!(item.at))
        );
    }
    if doc["survey"].is_object() {
        preview.push_str(
            "\nLe relevé partagé précédent sera remplacé. Les autres copies restent disponibles.",
        );
    }
    Ok(json!({"survey":latest,"preview":preview}))
}
pub(super) fn differences(doc: &Value) -> Result<Vec<usize>, String> {
    Survey::latest(doc)?.differences(&doc["snapshots"][0])
}
pub(super) fn render(s: &mut String, doc: &Value) {
    s.push_str(r#"<details><summary>Fusionner les relevés de plusieurs consoles</summary><p class="note">Échangez un fichier privé sans noms ni chemins. La date la plus récente l’emporte par unité. Les fiches restent issues de vos propres lectures.</p><div class="actions"><button class="outline" data-op="deskCensusExport" data-key="survey">Préparer le relevé fusionné</button><button class="outline" data-op="deskCensusOpen" data-key="survey">Comparer un relevé</button></div>"#);
    if let Some(at) = doc["surveyAt"].as_i64() {
        let snap = &doc["snapshots"][0];
        if doc["survey"]["scope"] == unit_key(&snap["units"][0]) {
            if let Ok(diff) = differences(doc) {
                let _ = write!(
                    s,
                    "<p>Dernière fusion le {} · {} unité(s) en écart</p>",
                    date(&json!(at)),
                    diff.len()
                );
                if !diff.is_empty() {
                    s.push_str(r#"<button class="soft" data-op="deskCensusPlan" data-key="survey">Préparer la relecture des écarts</button>"#);
                }
            }
        }
    }
    s.push_str("</details>");
}
