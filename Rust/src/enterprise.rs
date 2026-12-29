//! Identité d’entreprise figée pour la durée du processus. Les observations
//! de l’API ne peuvent ni désigner un contrôleur de domaine ni ouvrir un droit.
use crate::{prefs, string, studio::escape};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fmt::Write;
type Data = Result<Value, String>;
#[derive(Default, Debug)]
pub struct Profile {
    pub domain: String,
    pub netbios: String,
    pub root: String,
    pub lab0: bool,
    pub scope: String,
    pub parent: String,
    pub sites: String,
    pub annexe: String,
    pub staging: String,
    pub label: String,
    pub ask: bool,
    pub offset: usize,
    pub width: usize,
    pub mode: String,
    pub site_mode: String,
}
#[cfg(all(windows, not(test)))]
fn detected() -> (String, String) {
    use windows::{core::PCWSTR, Win32::Networking::ActiveDirectory::*};
    unsafe {
        let mut buffer = std::ptr::null_mut();
        if DsRoleGetPrimaryDomainInformation(
            PCWSTR::null(),
            DsRolePrimaryDomainInfoBasic,
            &mut buffer,
        ) != 0
            || buffer.is_null()
        {
            return Default::default();
        }
        let info = &*(buffer as *const DSROLE_PRIMARY_DOMAIN_INFO_BASIC);
        let read = |s: windows::core::PWSTR| {
            if s.is_null() {
                String::new()
            } else {
                s.to_string().unwrap_or_default()
            }
        };
        let result = (
            read(info.DomainNameDns).to_ascii_lowercase(),
            read(info.DomainNameFlat).to_ascii_uppercase(),
        );
        DsRoleFreeMemory(buffer.cast());
        result
    }
}
#[cfg(test)]
fn detected() -> (String, String) {
    ("wxdemo.local".into(), "WXDEMO".into())
}
#[cfg(not(any(windows, test)))]
fn detected() -> (String, String) {
    Default::default()
}
fn trusted_dns(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 253
        && s.split('.').all(|t| {
            !t.is_empty()
                && t.len() <= 63
                && !t.starts_with('-')
                && !t.ends_with('-')
                && t.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
}
fn under(dn: &str, base: &str) -> bool {
    // Même délimitation des OU que la frontière LDAP. Une virgule protégée
    // appartient au nom de l’unité et ne crée jamais de parent supplémentaire.
    !base.is_empty()
        && dn.len() <= 2048
        && (dn.eq_ignore_ascii_case(base) || crate::directory::ou_below(dn, base))
}
fn config(domain: &str, netbios: &str, v: &Value) -> Result<Profile, String> {
    let mut p = Profile::default();
    if trusted_dns(domain) && trusted_dns(netbios) {
        p.domain = domain.to_string();
        p.netbios = netbios.to_string();
        p.root = domain
            .split('.')
            .map(|s| format!("DC={s}"))
            .collect::<Vec<_>>()
            .join(",");
    }
    let existing = !v.is_null();
    if existing && v["domain"] != p.domain {
        return Err("Le domaine a changé. Vérifiez à nouveau les unités.".into());
    }
    let name = string(&v["label"]);
    if name.chars().count() > 48 || name.chars().any(char::is_control) {
        return Err("Libellé d’organisation invalide.".into());
    }
    p.mode = if existing {
        string(&v["mode"]).to_owned()
    } else {
        "auto".into()
    };
    let known =
        p.domain.eq_ignore_ascii_case("wxdemo.local") && p.netbios.eq_ignore_ascii_case("WXDEMO");
    if !matches!(p.mode.as_str(), "auto" | "generic" | "local") || (!known && p.mode == "local") {
        return Err("Profil d’organisation incompatible avec ce domaine.".into());
    }
    p.lab0 = known
        && (p.mode == "local"
            || p.mode == "auto"
                && (cfg!(test)
                    || std::env::var("COMPUTERNAME")
                        .is_ok_and(|s| crate::directory::codes(&s).is_some())));
    p.label = if !name.is_empty() {
        name.into()
    } else if p.lab0 {
        "DEMO 00".into()
    } else if !p.netbios.is_empty() {
        p.netbios.clone()
    } else {
        "Parc WAPT".into()
    };
    p.ask = v["ask"] == true;
    p.site_mode = if existing {
        string(&v["siteMode"]).to_string()
    } else {
        "auto".into()
    };
    if !matches!(&*p.site_mode, "auto" | "name" | "ad" | "unit") {
        return Err("Sélectionnez une règle de site.".into());
    }
    p.width = v["width"].as_u64().unwrap_or(2) as usize;
    p.offset = v["offset"].as_u64().unwrap_or(1) as usize;
    if !(1..=8).contains(&p.width) || !(1..=63).contains(&p.offset) || p.offset + p.width > 64 {
        return Err("Position ou longueur du code incorrecte.".into());
    }
    if p.lab0 {
        p.scope = format!("OU=990001-DEMO Exempleville,OU=Entreprise Test,{}", p.root);
        p.parent = format!("OU=Postes,{}", p.scope);
        p.sites = format!("OU=SITES,OU=WINDOWS 11,{}", p.parent);
        p.annexe = format!("OU=WINDOWS 11,OU=Annexe,{}", p.parent);
        p.staging = format!("OU=Staging,{}", p.parent);
    } else {
        let s = string(&v["scope"]);
        let a = string(&v["parent"]);
        if !s.is_empty() && (!under(s, &p.root) || s.eq_ignore_ascii_case(&p.root)) {
            return Err(
                "Choisissez une OU de lecture sous le domaine Windows. La racine n’est pas admise."
                    .into(),
            );
        }
        if !a.is_empty() && !under(a, s) {
            return Err("L’OU des postes doit relever de la branche de lecture validée.".into());
        }
        p.scope = s.into();
        p.parent = a.into();
        if !p.parent.is_empty() {
            p.sites = p.parent.clone()
        }
    }
    Ok(p)
}
static ACTIVE: std::sync::OnceLock<Profile> = std::sync::OnceLock::new();
pub fn active() -> &'static Profile {
    ACTIVE.get_or_init(|| {
        let (d, n) = detected();
        let raw = prefs::company_data().and_then(|value| match value {
            Some(s) => serde_json::from_str(&s).map_err(|_| "Profil non lisible.".to_string()),
            None => Ok(crate::master::rules(&d).unwrap_or(Value::Null)),
        });
        raw.and_then(|mut r| {
            if crate::master::portable_active() && r.is_object() {
                if let Some(rules) = crate::master::item("rules") {
                    for key in ["siteMode", "width", "offset"] {
                        r[key] = rules[key].clone()
                    }
                }
            }
            config(&d, &n, &r)
        })
        .unwrap_or_else(|_| {
            config(
                &d,
                &n,
                &json!({"mode":"generic","siteMode":"auto","domain":d}),
            )
            .unwrap_or_default()
        })
    })
}
impl Profile {
    pub(crate) fn rules(&self) -> Value {
        json!({"siteMode":self.site_mode,"offset":self.offset,"width":self.width})
    }
    pub fn info(&self) -> Value {
        json!({"domain":self.domain,"netbios":self.netbios,"label":self.label,"lab0":self.lab0,"scope":self.scope,"parent":self.parent,"ask":self.ask})
    }
}
fn suggestions(p: &Profile, hosts: &[Value]) -> Vec<(String, usize)> {
    let mut result = BTreeMap::new();
    for h in hosts {
        let mut name = string(&h["ou"]);
        if !under(name, &p.root) {
            continue;
        }
        while !name.eq_ignore_ascii_case(&p.root) {
            *result.entry(name.to_string()).or_insert(0usize) += 1;
            let Some((_, tail)) = crate::directory::split_dn(name) else {
                break;
            };
            name = tail;
        }
    }
    let mut rows = result.into_iter().collect::<Vec<_>>();
    rows.sort_by(|(a, n), (b, m)| {
        m.cmp(n)
            .then_with(|| b.len().cmp(&a.len()))
            .then_with(|| a.cmp(b))
    });
    rows
}
#[derive(Default)]
pub struct State {
    pending: Option<Value>,
    draft: Option<Value>,
}
fn select(html: &mut String, k: &str, title: &str, val: &str, items: &[(&str, &str)]) {
    let _ = write!(
        html,
        r#"<label class="field"><span>{title}</span><select name="{k}">"#
    );
    for (v, t) in items {
        let _ = write!(
            html,
            r#"<option value="{v}"{}>{t}</option>"#,
            if *v == val { " selected" } else { "" }
        );
    }
    html.push_str("</select></label>");
}
impl State {
    pub fn run(&mut self, v: &Value, hosts: &[Value]) -> Data {
        let p = active();
        let mut message = "";
        let choices = suggestions(p, hosts);
        match string(&v["op"]) {
            "open" | "cancel" => self.pending = None,
            "auto" => {
                self.pending = Some(json!({"domain":p.domain,"mode":"auto","siteMode":"auto"}));
            }
            "preview" => {
                let num = |k: &str| {
                    string(&v[k])
                        .parse::<u64>()
                        .map_err(|_| "Saisissez une position et une longueur numériques.")
                };
                let mut draft = json!({"domain":p.domain,"mode":v["mode"],"label":string(&v["label"]),"scope":string(&v["scope"]),"parent":string(&v["parent"]),"ask":v["ask"]=="1","offset":num("offset")?,"width":num("width")?,"siteMode":v["siteMode"]});
                if !string(&v["suggestion"]).is_empty() {
                    let value = string(&v["suggestion"]);
                    if !choices.iter().any(|(dn, _)| dn == value) {
                        return Err("Unité absente de ce relevé.".into());
                    }
                    draft["scope"] = json!(value);
                }
                let projected = config(&p.domain, &p.netbios, &draft)?;
                if projected.lab0 {
                    draft["scope"] = Value::Null;
                    draft["parent"] = Value::Null;
                }
                self.pending = Some(draft);
            }
            "confirm" => {
                let d = self
                    .pending
                    .as_ref()
                    .ok_or("Vérifiez les changements avant d’enregistrer.")?;
                let validated = config(&p.domain, &p.netbios, d)?;
                prefs::save_company_data(d, &validated.rules())?;
                self.draft = self.pending.take();
                message = if crate::master::writable() {
                    "Règles de code site enregistrées dans WAPTEXT-Master.json. Fermez puis rouvrez WAPTEXT pour changer de profil."
                } else {
                    "Configuration enregistrée. Fermez puis rouvrez WAPTEXT pour changer de profil."
                };
            }
            _ => return Err("Commande d’organisation inconnue.".into()),
        }
        let mut h = String::from(
            r#"<div class="stack"><section class="card tint"><div class="between"><h2>Détection locale</h2><div class="actions"><button class="soft" data-view="Reglages">Réglages et transferts</button><button class="outline" data-view="Compte">Comptes</button></div></div><div class="ws-grid">"#,
        );
        let metric = |h: &mut String, label: &str, value: &str| {
            let _ = write!(
                h,
                r#"<div class="ws-metric"><strong>{}</strong><span>{label}</span></div>"#,
                escape(value)
            );
        };
        metric(
            &mut h,
            "Domaine de l’ordinateur",
            if p.domain.is_empty() {
                "Hors domaine"
            } else {
                &p.domain
            },
        );
        metric(&mut h, "Organisation active", &p.label);
        metric(
            &mut h,
            "Client wapt-get",
            crate::profile::client::detect()
                .map(|(_, origin)| origin)
                .unwrap_or_else(|reason| reason),
        );
        metric(
            &mut h,
            "OU observées dans le domaine",
            &choices.len().to_string(),
        );
        h.push_str(r#"</div><p>Le compte courant ouvre la session WAPT. Les comptes d’assistance sont indépendants. Les OU du relevé servent de suggestions et ne donnent aucun droit d’écriture.</p></section>"#);
        let _ = write!(h, "<p>{}</p>", crate::master::summary());
        if !message.is_empty() {
            let _ = write!(h, r#"<div class="ws-alert">{message}</div>"#);
        }
        if let Some(v) = &self.pending {
            let n = config(&p.domain, &p.netbios, v)?;
            let destination = if crate::master::writable() {
                "Les règles de site seront enregistrées dans WAPTEXT-Master.json. Les unités et les choix de connexion restent dans votre profil Windows."
            } else {
                "Le choix est enregistré dans votre profil Windows."
            };
            let _ = write!(
                h,
                r#"<section class="card"><h2>Vérifier le prochain démarrage</h2><p>{} · {} · {} · {} </p><div class="ws-pair"><div><strong>Lecture AD</strong><p>{}</p></div><div><strong>OU des postes</strong><p>{}</p></div></div><p>{destination} Vérifiez ces périmètres avant d’accepter.</p><div class="actions"><button class="gradient" data-op="confirm">Enregistrer pour le prochain lancement</button><button class="outline" data-op="cancel">Annuler</button></div></section>"#,
                escape(&n.label),
                if n.lab0 {
                    "Nomenclature DEMO 00"
                } else {
                    "Profil générique"
                },
                match n.site_mode.as_str() {
                    "ad" => "Site AD",
                    "unit" => "OU",
                    "name" => "Code du nom",
                    _ => "Détection automatique",
                },
                if n.ask {
                    "Connexion proposée"
                } else {
                    "Connexion à la demande"
                },
                if n.scope.is_empty() {
                    "Désactivée".into()
                } else {
                    escape(&n.scope)
                },
                if n.parent.is_empty() {
                    "Désactivée".into()
                } else {
                    escape(&n.parent)
                }
            );
        } else {
            let next = self
                .draft
                .as_ref()
                .and_then(|d| config(&p.domain, &p.netbios, d).ok());
            let p = next.as_ref().unwrap_or(p);
            let custom = if p.lab0 { "" } else { p.scope.as_str() };
            let _ = write!(
                h,
                r#"<form class="card"><h2>Profil de l’entreprise</h2><div class="ws-pair"><label class="field"><span>Nom affiché · vide pour le choix automatique</span><input name="label" maxlength="48" value="{}"></label>"#,
                escape(&p.label)
            );
            let mut modes = vec![
                ("auto", "Automatique selon le domaine et le poste"),
                ("generic", "Générique"),
            ];
            if p.domain == "wxdemo.local" {
                modes.push(("local", "DEMO 00"))
            }
            select(&mut h, "mode", "Modèle de parc", &p.mode, &modes);
            select(
                &mut h,
                "siteMode",
                "Détection du site",
                &p.site_mode,
                &[
                    ("auto", "Automatique"),
                    ("ad", "Site AD déclaré"),
                    ("unit", "OU d’appartenance"),
                    ("name", "Code dans le nom du poste"),
                ],
            );
            let _ = write!(
                h,
                r#"<div class="ws-row"><label class="field"><span>Position dans le nom · dès 1</span><input type="number" min="1" max="63" name="offset" value="{}"></label><label class="field"><span>Longueur du code</span><input type="number" min="1" max="8" name="width" value="{}"></label></div></div>
    <label class="check"><input type="checkbox" name="ask" value="1"{}> Proposer un compte d’assistance après la première connexion WAPT</label>
    <details><summary>Unités d’organisation du profil générique</summary><div class="stack"><p>Les deux champs peuvent rester vides pour travailler uniquement avec WAPT. Sélectionnez une OU puis vérifiez le chemin de lecture. L’OU des postes est à définir séparément.</p>
    <label class="field"><span>Branche détectée à utiliser en lecture</span><select name="suggestion"><option value="">Conserver le champ ci-dessous</option>"#,
                p.offset,
                p.width,
                if p.ask { " checked" } else { "" }
            );
            for (dn, n) in choices {
                let _ = write!(
                    h,
                    r#"<option value="{}">{n} · {}</option>"#,
                    escape(&dn),
                    escape(&dn)
                );
            }
            let _ = write!(
                h,
                r#"</select></label><label class="field"><span>Branche de lecture</span><input name="scope" value="{}"></label><label class="field"><span>OU des postes · facultative</span><input name="parent" value="{}"></label></div></details><div class="actions"><button class="gradient" data-op="preview">Vérifier les réglages</button><button type="button" class="outline" data-op="auto">Rétablir la détection automatique</button><button type="button" class="link" data-view="Lieux">Gérer les lieux</button></div></form>"#,
                escape(custom),
                if p.lab0 {
                    String::new()
                } else {
                    escape(&p.parent)
                }
            );
        }
        h.push_str("</div>");
        Ok(json!({"html":h}))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn automatic_detection_exports_validated_defaults() {
        let draft = json!({"domain":"example.invalid","mode":"auto","siteMode":"auto"});
        let rules = config("example.invalid", "EXAMPLE", &draft)
            .unwrap()
            .rules();
        assert_eq!(rules, json!({"siteMode":"auto","width":2,"offset":1}));
        let portable = json!({"format":"WAPTEXT-Master-2","rules":rules});
        assert_eq!(
            crate::master::checked(&portable.to_string()),
            Some(portable)
        );
    }
    #[test]
    fn escaped_unit_is_one_suggestion_and_never_extends_scope() {
        let scope = r"OU=Centre\, Nord,DC=example,DC=invalid";
        let parent = format!(r"OU=PC\2BPortables,{scope}");
        let d = json!({"domain":"example.invalid","mode":"generic","siteMode":"auto","scope":scope,"parent":parent});
        let p = config("example.invalid", "EXAMPLE", &d).unwrap();
        let rows = suggestions(&p, &[json!({"ou":parent})]);
        assert_eq!(rows, vec![(parent, 1), (scope.to_owned(), 1)]);
        assert!(!under(
            r"OU=Faux\,OU=Centre\, Nord,DC=example,DC=invalid",
            scope
        ));
        assert!(!under(r"OU=Test\00,DC=example,DC=invalid", &p.root));
        assert!(!under(r"CN=Groupe,DC=example,DC=invalid", &p.root));
    }
    #[test]
    fn domaine_courant_seulement() {
        let mut d = json!({"domain":"exemple.invalid","mode":"generic","siteMode":"auto","scope":"OU=Nord,DC=exemple,DC=invalid","parent":"OU=Clients,OU=Nord,DC=exemple,DC=invalid"});
        let parse = |v: &Value| config("exemple.invalid", "EXEMPLE", v);
        let p = parse(&d).unwrap();
        assert!(!p.lab0 && p.label == "EXEMPLE");
        for a in [
            "OU=Clients,OU=Sud,DC=exemple,DC=invalid",
            "OU=Nord,DC=autre,DC=invalid",
            "DC=exemple,DC=invalid",
            r"OU=Faux\,OU=Nord,DC=exemple,DC=invalid",
        ] {
            d["parent"] = json!(a);
            assert!(parse(&d).is_err());
        }
        assert!(!config("", "", &Value::Null).unwrap().lab0);
        let rows = vec![
            json!({"ou":p.parent}),
            json!({"ou":p.parent}),
            json!({"ou":"OU=Autre,DC=hors,DC=scope"}),
        ];
        assert_eq!(suggestions(&p, &rows).len(), 2);
    }
}
