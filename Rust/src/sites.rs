//! Projection de lecture uniquement. L'unité cible et le nom proposé sont
//! toujours vérifiés par directory.rs lors d'une opération d'écriture.
use crate::{directory::codes, string};
use serde_json::{json, Value};

fn code(text: &str) -> bool {
    text.len() == 2 && text.bytes().all(|c| c.is_ascii_alphabetic())
}
fn short(s: &str) -> &str {
    s.split('.').next().unwrap_or("").trim()
}

pub fn branch(dn: &str) -> Option<(String, String)> {
    // Ne jamais considérer la suite d'une virgule échappée comme une autre OU.
    let mut rest = dn.trim();
    let mut found = None;
    while let Some((rdn, tail)) = crate::directory::split_dn(rest) {
        rest = tail.trim();
        let Some((k, name)) = rdn.trim().split_once('=') else {
            continue;
        };
        if !k.eq_ignore_ascii_case("OU") {
            continue;
        }
        let parent = rest.split(',').next()?.trim().to_ascii_uppercase();
        let name = name.trim();
        if name.eq_ignore_ascii_case("STAGING") && parent == "OU=POSTES" {
            return Some(("PR".into(), "Préproduction".into()));
        }
        if !matches!(parent.as_str(), "OU=SITES" | "OU=WINDOWS 11") {
            continue;
        }
        if ["PREPROD", "990_PREPROD", "808", "990_PROD_A_NOMMER"]
            .contains(&name.to_ascii_uppercase().as_str())
        {
            return Some(("PR".into(), "Préproduction".into()));
        }
        let name = name.replace("\\,", ",");
        if name.contains('\\') || name.contains('+') {
            continue;
        }
        let mut parts: Vec<_> = name
            .split(|c: char| c.is_whitespace() || "-_()[]".contains(c))
            .filter(|p| !p.is_empty())
            .collect();
        if parts
            .first()
            .is_some_and(|s| s.bytes().all(|b| b.is_ascii_digit()))
        {
            parts.remove(0);
        }
        let c = if parts.last().is_some_and(|s| code(s)) {
            parts.pop()?
        } else if parts.first().is_some_and(|s| code(s)) {
            parts.remove(0)
        } else {
            continue;
        };
        if found.is_some() {
            return None;
        }
        found = Some((c.to_ascii_uppercase(), parts.join(" ")));
    }
    found
}

pub fn annotate(row: &mut Value) {
    annotate_for(row, crate::enterprise::active())
}
fn annotate_for(row: &mut Value, profile: &crate::enterprise::Profile) {
    let name = short(string(&row["name"]));
    let fq = short(string(&row["fqdn"]));
    let bad = !fq.is_empty() && !name.is_empty() && !name.eq_ignore_ascii_case(fq);
    let parsed = codes(if name.is_empty() { fq } else { name }).filter(|_| !bad);
    let from_name = parsed.map(|p| p.0.to_ascii_uppercase()).unwrap_or_default();
    let service = parsed.map(|p| p.1.to_ascii_uppercase()).unwrap_or_default();
    let dn = string(&row["ou"]);
    let (mut ou, mut alias) = if profile.lab0 {
        branch(dn).unwrap_or_default()
    } else {
        Default::default()
    };
    if !profile.lab0 || profile.site_mode == "unit" && ou.is_empty() {
        let rdn = dn.split(',').next().unwrap_or("").trim();
        if let Some((kind, value)) = rdn.split_once('=') {
            let value = value.trim();
            if kind.eq_ignore_ascii_case("OU") && !value.contains(['\\', '+']) && value.len() <= 128
            {
                if let Some((name, c)) = value
                    .rsplit_once(['-', '_'])
                    .filter(|(_, c)| code(c.trim()))
                {
                    ou = c.trim().to_ascii_uppercase();
                    alias = name.trim().to_owned();
                } else if ![
                    "workstations",
                    "postes",
                    "ordinateurs",
                    "computers",
                    "windows 11",
                    "sites",
                ]
                .contains(&value.to_lowercase().as_str())
                {
                    ou = if code(value) {
                        value.to_ascii_uppercase()
                    } else {
                        value.to_string()
                    };
                }
            }
        }
    }
    let from_name = if profile.site_mode == "name" {
        let first = profile.offset.saturating_sub(1);
        (if name.is_empty() { fq } else { name })
            .get(first..first.saturating_add(profile.width))
            .filter(|n| !bad && n.bytes().all(|b| b.is_ascii_alphanumeric()))
            .map(str::to_ascii_uppercase)
            .unwrap_or_default()
    } else if profile.lab0 {
        from_name
    } else {
        String::new()
    };
    let service = if profile.lab0 { service } else { String::new() };
    let ad = string(&row["site"]);
    let specified = !ad.is_empty()
        && ![
            "default-first-site-name",
            "default first site name",
            "non renseigné",
            "n/a",
            "-",
            "—",
            "unknown",
        ]
        .contains(&ad.to_lowercase().as_str());
    let (resolved, source) = if profile.site_mode == "ad" && specified {
        (ad.to_string(), "Site AD seul")
    } else if profile.site_mode == "unit" && !ou.is_empty() {
        (ou.clone(), "Unité d’organisation")
    } else if !from_name.is_empty() {
        (
            from_name.clone(),
            if ou == from_name {
                "Nom et OU"
            } else {
                "Nom du poste"
            },
        )
    } else if !ou.is_empty() && (profile.lab0 || !specified || code(&ou)) {
        (ou.clone(), "Unité d’organisation")
    } else if specified {
        (
            if code(ad) {
                ad.to_ascii_uppercase()
            } else {
                ad.to_owned()
            },
            "Site AD seul",
        )
    } else {
        (String::new(), "Indéterminé")
    };
    let issue = if bad {
        "Nom incohérent"
    } else if resolved.is_empty() {
        "À identifier"
    } else if !from_name.is_empty() && code(&ou) && ou != from_name {
        "Écart nom / OU"
    } else {
        ""
    };
    row["businessSite"] = json!(resolved);
    row["siteOrigin"] = json!(source);
    row["siteIssue"] = json!(issue);
    row["serviceCode"] = json!(service);
    row["ouSite"] = json!(ou);
    row["siteLabelOU"] = json!(alias);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profil_entreprise_sans_nomenclature_locale() {
        let mut p = crate::enterprise::Profile {
            offset: 4,
            width: 3,
            site_mode: "name".into(),
            ..Default::default()
        };
        let mut r =
            json!({"name":"PC-LYO-0001","site":"Default-First-Site-Name","ou":"OU=Postes,DC=test"});
        annotate_for(&mut r, &p);
        assert_eq!(r["businessSite"], "LYO");
        p.site_mode = "auto".into();
        r["name"] = json!("P990001VA808010");
        annotate_for(&mut r, &p);
        assert_eq!(r["businessSite"], "");
        assert_eq!(r["serviceCode"], "");
        r["site"] = json!("Site Nord");
        annotate_for(&mut r, &p);
        assert_eq!(r["businessSite"], "Site Nord");
    }
    #[test]
    fn cas_dashboard_et_noms_alphanumeriques() {
        for n in [
            "p990001va808010",
            "V990001va7X5010.test.invalid",
            "s990001vaA02010",
        ] {
            let mut r = json!({"name":n,"site":"Default-First-Site-Name","ou":"OU=ASTRAL-VA,OU=SITES,OU=WINDOWS 11"});
            annotate(&mut r);
            assert_eq!(r["businessSite"], "VA");
            assert_eq!(r["siteOrigin"], "Nom et OU");
            assert_eq!(r["site"], "Default-First-Site-Name");
            assert_eq!(r["siteLabelOU"], "ASTRAL");
        }
    }
    #[test]
    fn les_ecarts_de_classement_ne_modifient_pas_la_cible() {
        let mut r = json!({"name":"p990001am802007","ou":"OU=STAGING,OU=Postes,DC=test","site":"Default-First-Site-Name"});
        annotate(&mut r);
        assert_eq!(r["businessSite"], "AM");
        assert_eq!(r["serviceCode"], "802");
        assert_eq!(r["ouSite"], "PR");
        assert_eq!(r["siteIssue"], "Écart nom / OU");
        r["fqdn"] = json!("autre.domaine");
        annotate(&mut r);
        assert_eq!(r["siteIssue"], "Nom incohérent");
        assert_eq!(r["businessSite"], "PR");
    }
    #[test]
    fn repli_ou_puis_site_ad_non_generique_uniquement() {
        for (dn, ad, expected) in [
            ("OU=Enfants,OU=Station Bêta-SB,OU=SITES,DC=test", "", "SB"),
            ("OU=AM-Arche Minérale,OU=WINDOWS 11,DC=test", "", "AM"),
            ("OU=Postes,DC=test", "Default-First-Site-Name", ""),
            ("OU=990_PREPROD,OU=SITES", "", "PR"),
            ("OU=Service,OU=Postes,DC=test", "Nord", "Nord"),
            ("OU=Postes,OU=990,DC=test", "SL", "SL"),
            ("OU=XX\\,OU=faux,OU=SITES", "", ""),
            ("OU=未知,OU=SITES", "", ""),
        ] {
            let mut r = json!({"name":"portable-01","ou":dn,"site":ad});
            annotate(&mut r);
            assert_eq!(r["businessSite"], expected)
        }
    }
}
