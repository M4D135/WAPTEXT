//! Fusion explicite de constats par unité. Seuls les comptes et les empreintes
//! circulent. Aucune identité ni cible ne peut être fournie par le fichier.
use super::{reconcile::complete, *};
use serde::{Deserialize, Serialize};

const FORMAT: &str = "waptext-ad-survey";
const INVALID_SURVEY: &str =
    "Relevé de synchronisation invalide. Vérifiez le format, la branche, les unités et les dates.";
const INCOMPATIBLE: &str = "Relevé précédent incompatible. Vérifiez la branche, les unités et l’horloge. Les écarts avec ce relevé sont indisponibles.";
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
enum Current {
    Ready(Survey),
    LocalOnly(Survey),
}
impl Current {
    fn ready(self) -> Result<Survey, String> {
        match self {
            Self::Ready(survey) => Ok(survey),
            Self::LocalOnly(_) => Err(INCOMPATIBLE.into()),
        }
    }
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
    fn latest(doc: &Value) -> Result<Current, String> {
        let local = Self::local(&doc["snapshots"][0])?;
        local.validate()?;
        if doc["survey"].is_null() && doc["surveyAt"].is_null() {
            return Ok(Current::Ready(local));
        }
        // Une fusion interrompue a pu remplacer les premières unités du candidat.
        // Garder le constat local intact pour un nouveau départ explicite.
        if let Ok(previous) = serde_json::from_value::<Self>(doc["survey"].clone()) {
            let mut candidate = local.clone();
            if candidate.combine(previous).is_ok() {
                return Ok(Current::Ready(candidate));
            }
        }
        Ok(Current::LocalOnly(local))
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
    serde_json::to_string_pretty(&Survey::latest(doc)?.ready()?).map_err(|_| INVALID_SURVEY.into())
}
pub(super) fn export_local(doc: &Value) -> Result<String, String> {
    let Current::LocalOnly(local) = Survey::latest(doc)? else {
        return Err(STALE.into());
    };
    serde_json::to_string_pretty(&local).map_err(|_| INVALID_SURVEY.into())
}
pub(super) fn plan(doc: &Value, body: &str) -> Data {
    let snap = &doc["snapshots"][0];
    let (mut latest, replacing) = match Survey::latest(doc)? {
        Current::Ready(survey) => (survey, false),
        Current::LocalOnly(local) => (local, true),
    };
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
            formats::at_plain(&json!(item.at))
        );
    }
    if replacing {
        let _ = write!(preview, "\n{INCOMPATIBLE} La confirmation remplacera le relevé précédent en utilisant uniquement la copie locale et le fichier choisi.");
    } else if doc["survey"].is_object() {
        preview.push_str(
            "\nLe relevé partagé précédent sera remplacé. Les autres copies restent disponibles.",
        );
    }
    Ok(json!({"survey":latest,"preview":preview}))
}
pub(super) fn differences(doc: &Value) -> Result<Vec<usize>, String> {
    Survey::latest(doc)?
        .ready()?
        .differences(&doc["snapshots"][0])
}
/// Le relevé mémorisé ne correspond plus à cette copie. À montrer d’emblée.
pub(super) fn blocked(doc: &Value) -> bool {
    !matches!(Survey::latest(doc), Ok(Current::Ready(_)))
}
pub(super) fn render(s: &mut String, doc: &Value) {
    let _ = write!(
        s,
        r#"<details{}><summary>Fusionner les relevés de plusieurs consoles</summary><p class="note">Échangez un fichier privé sans noms ni chemins. La date la plus récente l’emporte par unité. Les fiches restent issues de vos propres lectures.</p>"#,
        if blocked(doc) { " open" } else { "" }
    );
    match Survey::latest(doc) {
        Ok(Current::LocalOnly(_)) => {
            let _ = write!(
                s,
                r#"<p class="ws-alert">{INCOMPATIBLE} Comparez un nouveau relevé pour reprendre la fusion.</p><div class="actions"><button class="outline" data-op="deskCensusExport" data-key="localSurvey">Préparer le relevé local seul</button>"#
            );
        }
        Ok(Current::Ready(survey)) => {
            if let Some(at) = doc["surveyAt"].as_i64() {
                let Ok(diff) = survey.differences(&doc["snapshots"][0]) else {
                    let _ = write!(s, r#"<p class="ws-alert">{INCOMPATIBLE}</p></details>"#);
                    return;
                };
                let _ = write!(
                    s,
                    "<p>Dernière fusion le {} · {} unité(s) en écart</p>",
                    formats::at(&json!(at)),
                    diff.len()
                );
                if !diff.is_empty() {
                    s.push_str(r#"<button class="soft" data-op="deskCensusPlan" data-key="survey">Préparer la relecture des écarts</button>"#);
                }
            }
            s.push_str(r#"<div class="actions"><button class="outline" data-op="deskCensusExport" data-key="survey">Préparer le relevé fusionné</button>"#);
        }
        Err(_) => {
            let _ = write!(s, r#"<p class="ws-alert">{INVALID_SURVEY}</p></details>"#);
            return;
        }
    }
    s.push_str(r#"<button class="outline" data-op="deskCensusOpen" data-key="survey">Comparer un relevé</button></div></details>"#);
}
