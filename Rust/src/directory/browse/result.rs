//! Projection côté Rust. Les lignes, y compris les groupes d’un membre,
//! restent dans le périmètre de l’établissement. Aucun champ libre ni
//! identifiant de connexion du technicien ne figure dans les réponses.
use super::super::{beneath, card, json, split_dn, Data, HashSet, Value};
use super::{in_scope, text, Kind, Request, Result, STALE};

const LIMIT: usize = 32 * 1024 * 1024;
const INVALID: &str = "Objet d’annuaire non reconnu. Relisez la branche.";
const REDUCED: &str =
    "Réponse volumineuse. Précisez l’unité ou la recherche pour obtenir une liste complète.";

#[derive(Default)]
pub(in super::super) struct Object {
    pub(in super::super) guid: [u8; 16],
    pub(in super::super) dn: String,
    pub(in super::super) category: String,
    pub(in super::super) name: String,
    pub(in super::super) display: String,
    pub(in super::super) account: String,
    pub(in super::super) dns: String,
    pub(in super::super) flags: String,
    pub(in super::super) computed: String,
    pub(in super::super) lockout: String,
    pub(in super::super) expires: String,
    pub(in super::super) pwd_set: String,
    pub(in super::super) pwd_expires: String,
    pub(in super::super) last_logon: String,
    pub(in super::super) os: String,
    pub(in super::super) department: String,
    pub(in super::super) office: String,
    pub(in super::super) changed: String,
    pub(in super::super) groups: card::Groups,
    pub(in super::super) members: card::Groups,
}

// Un attribut illisible ne constitue jamais une preuve de bonne santé du compte.
fn user_status(row: &mut Value, o: &Object, detail: bool, now: time::OffsetDateTime) {
    use super::super::recovery::{display_utc, filetime};
    let flags = o.flags.parse::<u32>().ok();
    let computed = o.computed.parse::<u32>().ok();
    let never = flags.map(|v| v & 0x10000 != 0);
    row["locked"] = json!(computed.map(|n| n & 0x10 != 0));
    row["pwdExpired"] = json!(computed.map(|n| n & 0x800000 != 0));
    row["mustChange"] = json!(match o.pwd_set.as_str() {
        "0" => never.map(|v| !v),
        raw => filetime(raw).map(|_| false),
    });
    let until = filetime(&o.expires);
    row["accountExpiry"] = json!(match until {
        None if matches!(o.expires.as_str(), "0" | "9223372036854775807") => "never",
        None => "unknown",
        Some(t) if t <= now => "expired",
        Some(t) if t - now <= time::Duration::days(14) => "soon",
        Some(_) => "future",
    });
    row["accountUntil"] = json!(until.map(display_utc).unwrap_or_default());
    if detail {
        // Un ancien lockoutTime peut subsister après expiration du verrouillage.
        row["lockout"] = json!(o
            .lockout
            .parse::<u64>()
            .ok()
            .map(|v| v.to_string())
            .unwrap_or_default());
        let date = |s| filetime(s).map(display_utc).unwrap_or_default();
        row["pwdSetAt"] = json!(date(&o.pwd_set));
        row["pwdUntil"] = json!(date(&o.pwd_expires));
        row["pwdNever"] = json!(never);
        row["lastLogonApprox"] = json!(date(&o.last_logon));
    }
}

fn guid(bytes: [u8; 16]) -> String {
    // Les trois premiers champs de l’objectGUID sont en petit-boutiste.
    let [a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p] = bytes;
    format!("{d:02x}{c:02x}{b:02x}{a:02x}-{f:02x}{e:02x}-{h:02x}{g:02x}-{i:02x}{j:02x}-{k:02x}{l:02x}{m:02x}{n:02x}{o:02x}{p:02x}")
}
fn relation(mut list: card::Groups) -> (Vec<String>, bool) {
    let count = list.rows.len();
    list.rows.retain(|dn| in_scope(dn, true));
    list.partial |= count != list.rows.len();
    list.rows.sort_unstable_by_key(|s| s.to_lowercase());
    list.rows.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    (list.rows, list.partial)
}

pub(in super::super) struct Rows<'a> {
    request: &'a Request,
    rows: Vec<Value>,
    seen: HashSet<[u8; 16]>,
    bytes: usize,
    limited: bool,
    missing: bool,
    now: time::OffsetDateTime,
}
impl<'a> Rows<'a> {
    pub(in super::super) fn new(request: &'a Request) -> Self {
        Self {
            request,
            rows: Vec::new(),
            seen: HashSet::new(),
            bytes: 0,
            limited: false,
            missing: false,
            now: time::OffsetDateTime::now_utc(),
        }
    }
    fn project(&mut self, o: Object) -> Data {
        let q = self.request;
        let (actual, kind) = match o
            .category
            .split(',')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str()
        {
            "cn=person" => (Kind::User, "user"),
            "cn=computer" => (Kind::Computer, "computer"),
            "cn=group" => (Kind::Group, "group"),
            "cn=organizational-unit" => (Kind::Branch, "ou"),
            "cn=container" => (Kind::Branch, "container"),
            _ => return Err(INVALID.into()),
        };
        let branch = q.kind == Kind::Branch;
        if (q.kind != actual && q.kind != Kind::All)
            || branch != (actual == Kind::Branch)
            || !in_scope(&o.dn, !branch)
            || o.guid == [0; 16]
            || !text(&o.name, 512)
        {
            return Err(INVALID.into());
        }
        let id = guid(o.guid);
        if let Some(expected) = &q.id {
            if id != *expected || !o.dn.eq_ignore_ascii_case(&q.base) {
                return Err(STALE.into());
            }
        } else {
            let (_, parent) = split_dn(&o.dn).ok_or(INVALID)?;
            if !(if q.recursive {
                beneath(parent, &q.base)
            } else {
                parent.eq_ignore_ascii_case(&q.base)
            }) {
                return Err(STALE.into());
            }
        }
        let enabled = matches!(actual, Kind::Computer | Kind::User)
            .then(|| o.flags.parse::<u32>().ok().map(|flags| flags & 2 == 0))
            .flatten();
        let safe = |s: &str| {
            if text(s, 512) {
                s.to_owned()
            } else {
                String::new()
            }
        };
        let mut row = json!({"name":o.name,"id":id,"kind":kind,"dn":o.dn,
            "display":safe(&o.display),"account":safe(&o.account),"enabled":enabled,
            "dns":if actual==Kind::Computer {safe(&o.dns)} else {String::new()}});
        if actual == Kind::User {
            user_status(&mut row, &o, q.id.is_some(), self.now);
        }
        if q.id.is_some() {
            if matches!(actual, Kind::User | Kind::Computer) {
                row["flags"] = json!(o.flags.parse::<u32>().ok());
            }
            let (groups, partial) = relation(o.groups);
            self.missing |= partial;
            row["groups"] = json!(groups);
            row["groupsPartial"] = json!(partial);
            row["department"] = json!(safe(&o.department));
            row["office"] = json!(safe(&o.office));
            row["os"] = json!(safe(&o.os));
            row["changed"] = json!(card::changed(&o.changed).unwrap_or_default());
            if actual == Kind::Group {
                let (members, partial) = relation(o.members);
                self.missing |= partial;
                row["members"] = json!(members);
                row["membersPartial"] = json!(partial);
            }
        }
        Ok(row)
    }
    /// false demande l’arrêt de la pagination, avec avertissement explicite.
    pub(in super::super) fn push(&mut self, o: Object) -> Result<bool> {
        if !self.seen.insert(o.guid) {
            return Err(STALE.into());
        }
        let row = self.project(o)?;
        let bytes = row.to_string().len();
        if self.bytes.saturating_add(bytes) > LIMIT {
            self.limited = true;
            return Ok(false);
        }
        self.bytes += bytes;
        self.rows.push(row);
        Ok(true)
    }
    pub(in super::super) fn finish(mut self) -> Data {
        let q = self.request;
        let op = if q.id.is_some() {
            if self.rows.len() != 1 {
                return Err(STALE.into());
            }
            "detail"
        } else if q.kind == Kind::Branch {
            "tree"
        } else {
            "list"
        };
        self.rows.sort_by_cached_key(|r| {
            (
                r["name"].as_str().unwrap_or_default().to_lowercase(),
                r["dn"].as_str().unwrap_or_default().to_lowercase(),
            )
        });
        let warning = if self.limited {
            REDUCED
        } else if self.missing {
            "Relations partielles ou non communiquées. Seuls les liens directs visibles dans le périmètre géré sont affichés."
        } else {
            ""
        };
        Ok(
            json!({"op":op,"base":q.base,"rows":self.rows,"partial":self.limited||self.missing,"warning":warning}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::OffsetDateTime;

    fn project(user: &Object, detail: bool) -> Value {
        let mut row = json!({});
        user_status(&mut row, user, detail, OffsetDateTime::UNIX_EPOCH);
        row
    }

    #[test]
    fn account_deadlines_distinguish_unknown_unlimited_and_two_week_window() {
        for (raw, expected) in [
            ("", "unknown"),
            ("-1", "unknown"),
            ("erreur", "unknown"),
            ("0", "never"),
            ("9223372036854775807", "never"),
            ("116444736000000000", "expired"),
            ("116444736000000001", "soon"),
            ("116456832000000000", "soon"),
            ("116456832000000001", "future"),
        ] {
            let user = Object {
                expires: raw.into(),
                ..Default::default()
            };
            let row = project(&user, false);
            assert_eq!(row["accountExpiry"], expected, "{raw}");
            assert_eq!(
                row["accountUntil"] == "",
                matches!(expected, "unknown" | "never")
            );
            for field in ["locked", "pwdExpired", "mustChange"] {
                assert!(row[field].is_null());
            }
        }
    }

    #[test]
    fn password_dates_are_detail_only_and_zero_requires_an_expiry_policy() {
        let mut user = Object {
            flags: "512".into(),
            pwd_set: "0".into(),
            computed: (0x800000 | 0x10).to_string(),
            last_logon: "116444736000000000".into(),
            pwd_expires: "9223372036854775807".into(),
            ..Default::default()
        };
        let row = project(&user, false);
        assert!(row.get("lastLogonApprox").is_none());
        assert!(row.get("lockout").is_none());
        for field in ["locked", "pwdExpired", "mustChange"] {
            assert_eq!(row[field], true);
        }
        user.flags = (512 + 0x10000).to_string();
        user.computed = "0".into();
        let row = project(&user, true);
        assert_eq!(row["lastLogonApprox"], "01/01/1970 à 00 h 00 UTC");
        assert_eq!(row["pwdNever"], true);
        assert_eq!(row["mustChange"], false);
        assert_eq!(row["pwdSetAt"], "");
        assert_eq!(row["pwdUntil"], "");
        user.flags.clear();
        assert!(project(&user, true)["mustChange"].is_null());
    }
}
