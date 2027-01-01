//! L’appartenance par SID, une trace de protection et un libellé usuel
//! ne sont pas des preuves équivalentes. Ces repères restent consultatifs.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::domenia) enum Marker {
    KnownSid,
    Protected,
    Name,
    NoSid,
    Other,
}

fn usual_name(dn: &str) -> bool {
    let Some((name, _)) = relations::target(dn) else {
        return false;
    };
    matches!(
        fold(&name).as_str(),
        "administrateurs"
            | "administrators"
            | "admins du domaine"
            | "domain admins"
            | "administrateurs de l'entreprise"
            | "administrateurs de l’entreprise"
            | "enterprise admins"
            | "administrateurs du schema"
            | "schema admins"
            | "operateurs de compte"
            | "operateurs de comptes"
            | "account operators"
            | "operateurs de serveur"
            | "operateurs de serveurs"
            | "server operators"
            | "operateurs de sauvegarde"
            | "backup operators"
            | "operateurs d'impression"
            | "operateurs d’impression"
            | "print operators"
            | "proprietaires createurs de la strategie de groupe"
            | "group policy creator owners"
            | "dnsadmins"
    )
}

impl Marker {
    pub(in crate::domenia) fn read(group: &Value) -> Self {
        if group["privileged"] == true {
            Self::KnownSid
        } else if group["adminMarker"] == true {
            Self::Protected
        } else if usual_name(field(group, "dn")) {
            Self::Name
        } else if group["sidRead"] == false {
            Self::NoSid
        } else {
            Self::Other
        }
    }
    pub(in crate::domenia) fn flagged(self) -> bool {
        self <= Self::Name
    }
    pub(in crate::domenia) fn label(self) -> &'static str {
        match self {
            Self::KnownSid => "Groupe à privilèges reconnu par SID",
            Self::Protected => "Protection actuelle ou passée (adminCount = 1)",
            Self::Name => "Nom usuel à vérifier",
            Self::NoSid => "SID non vérifié",
            Self::Other => "",
        }
    }
    pub(super) fn render(self, out: &mut String) {
        if self != Self::Other {
            let _ = write!(out, " · {}", self.label());
        }
    }
}

pub(super) fn panel(out: &mut String, row: &Value, links: &Memberships) {
    let own = &row["nested"]["ownGroup"];
    if row["kind"] == "group"
        && own["id"] == row["id"]
        && field(own, "dn").eq_ignore_ascii_case(field(row, "dn"))
    {
        let marker = Marker::read(own);
        if marker != Marker::Other {
            out.push_str(r#"<p class="ws-alert">Groupe consulté"#);
            marker.render(out);
            out.push_str("</p>");
        }
    }
    for (title, predicate) in [
        ("Groupes à privilèges reconnus par SID", 0),
        ("Groupes à vérifier par protection ou par nom", 1),
        ("Groupes sans SID vérifiable", 2),
    ] {
        let mut rows: Vec<_> = links
            .by_id
            .values()
            .filter(|l| match predicate {
                0 => l.marker == Marker::KnownSid,
                1 => matches!(l.marker, Marker::Protected | Marker::Name),
                _ => l.marker == Marker::NoSid,
            })
            .collect();
        if rows.is_empty() {
            continue;
        }
        rows.sort_by_cached_key(|l| (l.marker, fold(l.dn)));
        let _ = write!(
            out,
            "<details><summary>{title} · {}</summary><ul>",
            rows.len()
        );
        for link in rows {
            let _ = write!(out, "<li>{} · ", e(link.dn));
            link.render(out);
            out.push_str("</li>");
        }
        out.push_str("</ul></details>");
    }
    out.push_str("<small>Un nom peut être réutilisé et une protection peut subsister. Les chemins lus ne prouvent aucun droit effectif sur une ressource. D’autres groupes peuvent donner des accès sensibles.</small>");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_group_name_alone_does_not_confirm_a_privilege() {
        for n in [
            "Opérateurs de sauvegarde",
            "Domain Admins",
            "Administrateurs du schéma",
            "DNSAdmins",
        ] {
            let mut item =
                json!({"dn":format!("CN={n},OU=Essai,{}",crate::enterprise::active().scope)});
            assert!(Marker::read(&item) == Marker::Name);
            item["adminMarker"] = json!(true);
            assert!(Marker::read(&item) == Marker::Protected);
            item["privileged"] = json!(true);
            assert!(Marker::read(&item) == Marker::KnownSid);
        }
        let item = json!({"dn":format!("CN=Domain Admins copie,OU=Administrateurs,{}",crate::enterprise::active().scope),"sidRead":false});
        assert!(Marker::read(&item) == Marker::NoSid);
        assert!(!Marker::read(&item).flagged());
    }
}
