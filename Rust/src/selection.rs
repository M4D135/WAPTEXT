//! Même décision d'éligibilité en lecture pour Postes, la CLI et les vagues.
//! Le client vérifie à nouveau les identités avant toute intervention.
use serde_json::Value;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Eligibility {
    Ambiguous,
    Invalid,
    Offline,
    Unknown,
    Ready,
}

impl Eligibility {
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::Ambiguous => "ambiguous",
            Self::Invalid => "invalid",
            Self::Offline => "offline",
            Self::Unknown => "unknown",
            Self::Ready => "ready",
        }
    }
}

pub(crate) fn classify(hosts: &[Value]) -> Vec<Eligibility> {
    use Eligibility::*;
    let repeated = crate::deploy::collisions(hosts);
    hosts
        .iter()
        .enumerate()
        .map(|(i, host)| {
            if repeated.contains(&i) {
                Ambiguous
            } else if crate::deploy::identity(host).is_err() {
                Invalid
            } else {
                match crate::insights::reach(&host["reachable"]) {
                    "Joignable" => Ready,
                    "Hors ligne" => Offline,
                    _ => Unknown,
                }
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn exclusions_sur_le_parc_entier() {
        let mut hosts: Vec<_> = (0..6)
            .map(|i| {
                json!({
                    "name":format!("PC{i}"),"fqdn":format!("pc{i}.example.invalid"),
                    "uuid":format!("10000000-0000-4000-8000-{i:012}"),"reachable":true
                })
            })
            .collect();
        hosts[1]["reachable"] = json!(false);
        hosts[2]["reachable"] = Value::Null;
        hosts[3]["fqdn"] = json!("192.0.2.1");
        hosts[5]["uuid"] = hosts[4]["uuid"].clone();
        use Eligibility::*;
        assert_eq!(
            classify(&hosts),
            [Ready, Offline, Unknown, Invalid, Ambiguous, Ambiguous]
        );
    }
}
