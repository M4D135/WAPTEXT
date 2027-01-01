//! Projection côté Rust. Les lignes, y compris les groupes d’un membre,
//! restent dans le périmètre de l’établissement. Seule la fiche détaillée
//! reçoit les coordonnées et la description de l’objet.
use super::super::{beneath, card, json, split_dn, Data, HashSet, Value};
use super::{in_scope, text, Kind, Request, Result, STALE};

const LIMIT: usize = 32 * 1024 * 1024;
const INVALID: &str = "Objet d’annuaire non reconnu. Relisez la branche.";
const UNRESOLVED: &str =
    "Identité absente ou ambiguë dans le périmètre actuel. Aucune action relancée.";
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
    pub(in super::super) profile_text: Vec<(&'static str, String)>,
    pub(in super::super) upn: String,
    pub(in super::super) mail: String,
    pub(in super::super) phone: String,
    pub(in super::super) title: String,
    pub(in super::super) manager: String,
    pub(in super::super) location: String,
    pub(in super::super) description: String,
    pub(in super::super) group_type: String,
    pub(in super::super) usn_changed: String,
    pub(in super::super) changed: String,
    pub(in super::super) groups: card::Groups,
    pub(in super::super) members: card::Groups,
    pub(in super::super) delegation: Option<Delegation>,
    /// Motif pour lequel l’aperçu refuserait toujours ce compte.
    pub(in super::super) barrier: Option<&'static str>,
    /// Constats de revue, complétés après la recherche.
    pub(in super::super) review: Option<Value>,
}

// Écarter toute la projection si une partie de la réponse est illisible.
// Les noms d’attributs ne sont ni conservés ni exposés à la vue.
#[derive(Default)]
pub(in super::super) struct Delegation {
    enable: bool,
    unlock: bool,
    editable: HashSet<&'static str>,
}

impl Delegation {
    pub(in super::super) fn read(
        values: impl ExactSizeIterator<Item = Option<String>>,
    ) -> Option<Self> {
        if !(1..=4096).contains(&values.len()) {
            return None;
        }
        let mut result = Self::default();
        for value in values {
            let name = value?;
            if !name.as_bytes().first()?.is_ascii_alphabetic()
                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            {
                return None;
            }
            result.enable |= name.eq_ignore_ascii_case("userAccountControl");
            result.unlock |= name.eq_ignore_ascii_case("lockoutTime");
            for &(key, _, attr, _, _) in super::super::account_edit::FIELDS {
                if name.eq_ignore_ascii_case(attr) {
                    result.editable.insert(key);
                }
            }
            for special in ["member", "accountExpires", "pwdLastSet"] {
                if name.eq_ignore_ascii_case(special) {
                    result.editable.insert(special);
                }
            }
        }
        Some(result)
    }

    fn for_kind(&self, kind: &str) -> Value {
        let mut projection = json!({});
        for (key, _) in super::super::account_edit::fields(kind) {
            projection[key] = json!(self.editable.contains(key));
        }
        let special: &[&str] = match kind {
            "user" => &["accountExpires", "pwdLastSet"],
            "group" => &["member"],
            _ => &[],
        };
        for &key in special {
            projection[key] = json!(self.editable.contains(key));
        }
        projection
    }
}

fn deadline(until: Option<time::OffsetDateTime>, now: time::OffsetDateTime) -> &'static str {
    match until {
        None => "unknown",
        Some(t) if t <= now => "expired",
        Some(t) if t - now <= time::Duration::days(14) => "soon",
        Some(_) => "future",
    }
}

// Un attribut illisible ne constitue jamais une preuve de bonne santé du compte.
fn user_status(row: &mut Value, o: &Object, detail: bool, now: time::OffsetDateTime) {
    use super::super::recovery::{display_utc, filetime};
    let flags = o.flags.parse::<u32>().ok();
    let computed = o.computed.parse::<u32>().ok();
    let never = flags.map(|v| v & 0x10000 != 0);
    row["pwdNever"] = json!(never);
    row["locked"] = json!(computed.map(|n| n & 0x10 != 0));
    row["pwdExpired"] = json!(computed.map(|n| n & 0x800000 != 0));
    row["mustChange"] = json!(match o.pwd_set.as_str() {
        "0" => never.map(|v| !v),
        raw => filetime(raw).map(|_| false),
    });
    let until = filetime(&o.expires);
    row["accountExpiry"] = json!(match o.expires.as_str() {
        "0" | "9223372036854775807" => "never",
        _ => deadline(until, now),
    });
    // MS-ADTS 3.1.1.4.5.33. Une échéance de mot de passe nulle peut
    // correspondre à un changement imposé. Seul le maximum signifie
    // absence d’échéance. Le bit d’expiration reste une indication séparée.
    row["pwdExpiry"] = json!(match o.pwd_expires.as_str() {
        "9223372036854775807" => "never",
        _ if never == Some(true) => "never",
        _ if row["pwdExpired"] == true => "expired",
        raw => deadline(filetime(raw), now),
    });
    row["accountUntil"] = json!(until.map(display_utc).unwrap_or_default());
    last_logon(row, &o.last_logon, detail, now);
    if detail {
        // Un ancien lockoutTime peut subsister après expiration du verrouillage.
        row["lockout"] = json!(o
            .lockout
            .parse::<u64>()
            .ok()
            .map(|v| v.to_string())
            .unwrap_or_default());
        let date = |s| filetime(s).map(display_utc).unwrap_or_default();
        row["pwdStamp"] = json!(o.pwd_set);
        row["pwdSetAt"] = json!(date(&o.pwd_set));
        row["pwdUntil"] = json!(date(&o.pwd_expires));
    }
}

fn days_since(when: time::OffsetDateTime, now: time::OffsetDateTime) -> Option<u64> {
    (when <= now).then(|| (now - when).whole_days() as u64)
}

fn changed_status(row: &mut Value, raw: &str, now: time::OffsetDateTime) {
    let (iso, age) = card::changed(raw)
        .map(|(iso, when)| (iso, days_since(when, now)))
        .unwrap_or_default();
    row["changed"] = json!(iso);
    row["changedDays"] = json!(age);
}

// lastLogonTimestamp est une approximation répliquée par AD. Une valeur
// absente ou future ne permet aucune conclusion sur l’inactivité d’un compte.
fn last_logon(row: &mut Value, raw: &str, detail: bool, now: time::OffsetDateTime) {
    use super::super::recovery::{display_utc, filetime};
    let seen = filetime(raw);
    row["lastLogonDays"] = json!(seen.and_then(|t| days_since(t, now)));
    if detail {
        row["lastLogonApprox"] = json!(seen
            .filter(|t| *t <= now)
            .map(display_utc)
            .unwrap_or_default());
    }
}

pub(in super::super) fn guid(bytes: [u8; 16]) -> String {
    // Les trois premiers champs de l’objectGUID sont en petit-boutiste.
    let [a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p] = bytes;
    format!("{d:02x}{c:02x}{b:02x}{a:02x}-{f:02x}{e:02x}-{h:02x}{g:02x}-{i:02x}{j:02x}-{k:02x}{l:02x}{m:02x}{n:02x}{o:02x}{p:02x}")
}
pub(in super::super) fn category(raw: &str) -> Result<(Kind, &'static str)> {
    Ok(
        match raw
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
        },
    )
}
fn relation(mut list: card::Groups) -> (Vec<String>, bool) {
    let count = list.rows.len();
    list.rows.retain(|dn| in_scope(dn, true));
    list.partial |= count != list.rows.len();
    list.rows.sort_unstable_by_key(|s| s.to_lowercase());
    list.rows.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    (list.rows, list.partial)
}

/// Champs lus un par un. Une valeur qui ne se laisse pas relire reste absente.
fn contact(row: &mut Value, o: &Object) {
    for (key, text) in &o.profile_text {
        if let Some((_, attr)) = super::super::account_edit::contact_fields()
            .find(|(allowed, _)| allowed == key)
        {
            use super::super::account_edit::phones;
            let valid = if phones::multiple(attr) {
                phones::canonical(text).is_ok_and(|s| s == *text)
            } else {
                phones::number(text)
            };
            if text.is_empty() || valid {
                row[*key] = json!(text);
            }
        } else if super::super::account_edit::profile_fields()
            .any(|(allowed, _)| allowed == *key)
        {
            // Le formulaire limite ces champs à 256 unités UTF-16.
            // Une adresse Unicode peut dépasser 512 octets en UTF-8.
            if super::text(text, 1024) && text.encode_utf16().count() <= 256 {
                row[*key] = json!(text);
            } else {
                row[*key] = json!("");
            }
        }
    }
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
        let (actual, kind) = category(&o.category)?;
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
        if !branch {
            changed_status(&mut row, &o.changed, self.now);
        }
        if actual == Kind::User {
            user_status(&mut row, &o, q.id.is_some(), self.now);
            if q.copy_manager && in_scope(&o.manager, true) {
                row["copyManager"] = json!(o.manager);
            }
        } else if actual == Kind::Computer {
            last_logon(&mut row, &o.last_logon, q.id.is_some(), self.now);
            row["os"] = json!(safe(&o.os));
        }
        // Les coordonnées restent sur la fiche et dans la recherche d’une personne.
        if actual == Kind::User && (q.id.is_some() || q.lookup) {
            contact(&mut row, &o);
        }
        if let Some(review) = o.review {
            row["review"] = review;
        }
        if q.lookup {
            row["title"] = json!(safe(&o.title));
            row["department"] = json!(safe(&o.department));
            row["mail"] = json!(safe(&o.mail));
            row["phone"] = json!(safe(&o.phone));
        }
        if q.id.is_some() {
            if let Some(hint) = &o.delegation {
                row["fieldRights"] = hint.for_kind(kind);
            }
            if matches!(actual, Kind::User | Kind::Computer) {
                row["flags"] = json!(o.flags.parse::<u32>().ok());
                if let Some(barrier) = o.barrier {
                    row["barrier"] = json!(barrier);
                }
                if let Some(hint) = o.delegation {
                    row["delegation"] = json!({"enable":hint.enable});
                    if actual == Kind::User {
                        row["delegation"]["unlock"] = json!(hint.unlock);
                    }
                }
            }
            if let Some(doubt) = o.groups.doubt {
                row["groupsDoubt"] = json!(doubt);
            }
            // Une liste que ce compte ne lit pas est annoncée sur sa relation. Elle
            // ne rend pas la fiche partielle pour les gestes sans rapport.
            let masked = o.groups.doubt.is_some();
            let (groups, partial) = relation(o.groups);
            self.missing |= partial && !masked;
            row["groups"] = json!(groups);
            row["groupsPartial"] = json!(partial);
            row["department"] = json!(safe(&o.department));
            row["office"] = json!(safe(&o.office));
            row["os"] = json!(safe(&o.os));
            row["description"] = json!(safe(&o.description));
            if matches!(actual, Kind::User | Kind::Group) {
                row["mail"] = json!(safe(&o.mail));
            }
            if actual == Kind::Computer {
                row["location"] = json!(safe(&o.location));
            }
            if matches!(actual, Kind::User | Kind::Group | Kind::Computer) {
                row["manager"] = json!(if in_scope(&o.manager, true) {
                    o.manager.as_str()
                } else {
                    ""
                });
            }
            if actual == Kind::User {
                row["upn"] = json!(safe(&o.upn));
                row["phone"] = json!(safe(&o.phone));
                row["title"] = json!(safe(&o.title));
            }
            if actual == Kind::Group {
                row["groupType"] = json!(o.group_type.parse::<i32>().ok());
                row["usnChanged"] = json!(o
                    .usn_changed
                    .parse::<u64>()
                    .ok()
                    .filter(|v| *v > 0 && *v <= i64::MAX as u64)
                    .map(|v| v.to_string())
                    .unwrap_or_default());
                if let Some(doubt) = o.members.doubt {
                    row["membersDoubt"] = json!(doubt);
                }
                let masked = o.members.doubt.is_some();
                let (members, partial) = relation(o.members);
                self.missing |= partial && !masked;
                row["members"] = json!(members);
                row["membersPartial"] = json!(partial);
            }
        }
        Ok(row)
    }
    /// false demande l’arrêt de la pagination, avec avertissement explicite.
    pub(in super::super) fn push(&mut self, o: Object) -> Result<bool> {
        // Même si un serveur renvoie un homonyme ou une seconde ligne,
        // ne conserver aucune réponse ambiguë pour vérifier un reçu.
        if self
            .request
            .identity
            .is_some_and(|id| id != o.guid || !self.rows.is_empty())
        {
            return Err(UNRESOLVED.into());
        }
        if self
            .request
            .exact_dn
            .as_ref()
            .is_some_and(|dn| !dn.eq_ignore_ascii_case(&o.dn) || !self.rows.is_empty())
        {
            return Err(STALE.into());
        }
        if !self.seen.insert(o.guid) {
            return Err(STALE.into());
        }
        if self.request.lookup && self.rows.len() == super::lookup::LIMIT {
            self.limited = true;
            return Ok(false);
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
        if q.identity.is_some() && (self.rows.len() != 1 || self.limited || self.missing) {
            return Err(UNRESOLVED.into());
        }
        let op = if q.id.is_some() {
            if self.rows.len() != 1 {
                return Err(STALE.into());
            }
            "detail"
        } else if q.kind == Kind::Branch {
            "tree"
        } else if q.review {
            "review"
        } else {
            "list"
        };
        self.rows.sort_by_cached_key(|r| {
            (
                r["name"].as_str().unwrap_or_default().to_lowercase(),
                r["dn"].as_str().unwrap_or_default().to_lowercase(),
            )
        });
        let warning = if self.limited && q.lookup {
            format!(
                "L’annuaire s’arrête à {} réponses, d’autres peuvent manquer.",
                super::lookup::LIMIT
            )
        } else if self.limited {
            REDUCED.into()
        } else if self.missing {
            "Relations partielles ou non communiquées. Seuls les liens directs visibles dans le périmètre géré sont affichés.".into()
        } else {
            String::new()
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
    fn password_expiry_and_user_last_logon_do_not_depend_on_account_expiration() {
        let mut user = Object {
            expires: "0".into(),
            flags: "512".into(),
            last_logon: "116418816000000000".into(),
            ..Default::default()
        };
        for (raw, expected) in [
            ("", "unknown"),
            ("0", "unknown"),
            ("illisible", "unknown"),
            ("9223372036854775807", "never"),
            ("116444736000000000", "expired"),
            ("116444736000000001", "soon"),
            ("116456832000000000", "soon"),
            ("116456832000000001", "future"),
        ] {
            user.pwd_expires = raw.into();
            let row = project(&user, false);
            assert_eq!(row["accountExpiry"], "never");
            assert_eq!(row["pwdExpiry"], expected, "{raw}");
            assert_eq!(row["lastLogonDays"], 30);
            assert!(row.get("lastLogonApprox").is_none());
            assert!(row.get("pwdUntil").is_none());
        }
        user.pwd_expires.clear();
        user.computed = (0x800000).to_string();
        assert_eq!(project(&user, false)["pwdExpiry"], "expired");
        user.computed.clear();
        user.flags = (512 + 0x10000).to_string();
        assert_eq!(project(&user, false)["pwdExpiry"], "never");
        user.last_logon = "116444736000000001".into();
        let row = project(&user, true);
        assert!(row["lastLogonDays"].is_null());
        assert_eq!(row["lastLogonApprox"], "");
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
        assert_eq!(row["pwdNever"], false);
        assert!(row.get("lastLogonApprox").is_none());
        assert!(row.get("lockout").is_none());
        for field in ["locked", "pwdExpired", "mustChange"] {
            assert_eq!(row[field], true);
        }
        user.flags = (512 + 0x10000).to_string();
        assert_eq!(project(&user, false)["pwdNever"], true);
        user.computed = "0".into();
        let row = project(&user, true);
        assert_eq!(row["lastLogonApprox"], "01/01/1970 à 00 h 00 UTC");
        assert_eq!(row["pwdNever"], true);
        assert_eq!(row["mustChange"], false);
        assert_eq!(row["pwdSetAt"], "");
        assert_eq!(row["pwdUntil"], "");
        user.flags.clear();
        assert!(project(&user, false)["pwdNever"].is_null());
        assert!(project(&user, true)["mustChange"].is_null());
    }

    #[test]
    fn modification_timestamp_is_projected_separately_from_its_age() {
        let now = OffsetDateTime::UNIX_EPOCH;
        let mut row = json!({});
        for raw in ["", "19700230000000Z", "19700101000001Z"] {
            changed_status(&mut row, raw, now);
            assert!(row["changedDays"].is_null());
        }
        changed_status(
            &mut row,
            "19700101000000.0Z",
            now + time::Duration::hours(47),
        );
        assert_eq!(row["changed"], "1970-01-01T00:00:00Z");
        assert_eq!(row["changedDays"], 1);
    }

    #[test]
    fn computer_last_logon_is_an_estimate_in_complete_days_or_unknown() {
        let now = OffsetDateTime::UNIX_EPOCH;
        let mut row = json!({});
        for raw in ["", "0", "inconnu", "116444736000000001"] {
            last_logon(&mut row, raw, false, now);
            assert!(row["lastLogonDays"].is_null());
        }
        last_logon(&mut row, "116444736000000000", false, now);
        assert_eq!(row["lastLogonDays"], 0);
        assert!(row.get("lastLogonApprox").is_none());
        last_logon(
            &mut row,
            "116444736000000000",
            true,
            now + time::Duration::hours(49),
        );
        assert_eq!(row["lastLogonDays"], 2);
        assert_eq!(row["lastLogonApprox"], "01/01/1970 à 00 h 00 UTC");
    }
}
