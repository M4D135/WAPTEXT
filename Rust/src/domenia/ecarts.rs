//! Écarts entre le parc WAPT et les ordinateurs de l’annuaire. Ici, seulement les
//! lectures et ce qu’elles prouvent. La page rapproche les deux listes.
//! Une lecture filtrée, partielle ou limitée à une unité ne vaut jamais une absence.
use super::*;
use crate::studio::escape as e;
use std::sync::atomic::{AtomicU64, Ordering};

/// Au-delà, lire tous les ordinateurs demande moins d’allers et retours.
const TARGETED: usize = 160;
/// Deux conditions par poste. Un filtre d’inventaire en admet seize.
const TOGETHER: usize = 8;
const FILTER: usize = 1000;
/// Numéro de chaque lecture. La page ne montre jamais une autre lecture que celle de la vue.
static NEXT: AtomicU64 = AtomicU64::new(1);

#[derive(Default)]
pub(super) struct View {
    key: u64,
    data: Value,
    /// Recherche dont vient la lecture, pour suivre la recherche courante.
    mark: String,
    copies: Vec<(i64, String)>,
    no_copies: bool,
    no_filters: bool,
}
impl View {
    /// L’espace local est coupé dans les réglages : aucun écran ne doit le lire.
    pub(super) fn copies_off(&self) -> bool {
        self.no_copies
    }
    fn hold(&mut self, data: Value) -> Value {
        self.key = NEXT.fetch_add(1, Ordering::Relaxed);
        self.data = data;
        self.data["key"] = json!(self.key.to_string());
        self.data.clone()
    }
}

fn mark(r: &Reading) -> String {
    format!("{} {} {}", r.at, r.when, r.request)
}
/// Le domaine entier, pas une unité : seule cette base permet de conclure à une absence.
fn domain(base: &str) -> bool {
    !base.is_empty()
        && base
            .split(',')
            .all(|p| p.trim_start().get(..3).is_some_and(|p| p.eq_ignore_ascii_case("DC=")))
}
fn compact(rows: &[Value]) -> Vec<Value> {
    rows.iter()
        .filter(|r| r["kind"] == "computer")
        .map(|r| {
            let account = field(r, "account").trim_end_matches('$');
            let name = if account.is_empty() { field(r, "name") } else { account };
            let mut row = json!({"id":r["id"],"name":name,"dns":r["dns"],"enabled":r["enabled"],"days":r["lastLogonDays"]});
            if r["os"].is_string() {
                row["os"] = r["os"].clone()
            }
            row
        })
        .collect()
}
/// `limits` dit pourquoi la liste n’est pas tout le contenu de la base. Vide, elle l’est.
fn package(source: &str, label: String, at: i64, base: &str, mut limits: Vec<String>, rows: &[Value]) -> Value {
    let base = if base.is_empty() { &crate::enterprise::active().scope } else { base };
    let (whole, everywhere) = (limits.is_empty(), domain(base));
    if !everywhere {
        let name = crate::directory::split_dn(base).and_then(|(rdn, _)| rdn.split_once('=')).map_or(base, |p| p.1);
        limits.push(format!("Seule la branche {name} a été lue."));
    }
    let rows = compact(rows);
    // Une copie ne garde pas le système, et un compte peut ne pas avoir le droit de le lire.
    let systems = rows.is_empty() || rows.iter().any(|r| !field(r, "os").is_empty());
    json!({"source":source,"label":label,"at":at,"base":base,"whole":whole,"complete":whole && everywhere,
        "limits":limits,"systems":systems,"rows":rows})
}
/// Ce qu’une demande de recherche laisse de côté.
fn limits(request: &Value, warning: &str) -> Vec<String> {
    let mut out = Vec::new();
    if !warning.is_empty() {
        out.push(warning.to_owned())
    }
    if field(request, "op") != "list" || request["ldap"].is_string() || !field(request, "query").is_empty() {
        out.push("La recherche ne retient qu’une partie des ordinateurs.".into())
    }
    if request["recursive"] != true {
        out.push("Les sous-unités n’ont pas été lues.".into())
    }
    out
}
fn computers(r: &Reading) -> bool {
    r.relation.is_none() && r.request["op"] == "list" && matches!(field(&r.request, "kind"), "computer" | "all")
}
fn copied(copy: &Value) -> Value {
    let mut out = limits(&copy["criteria"]["search"], "");
    if copy["partial"] != false {
        out.push("La copie vient d’une lecture partielle.".into())
    }
    let criteria = &copy["criteria"];
    if criteria["filter"].as_object().is_none_or(|f| !f.is_empty())
        || criteria["limitedToSelection"] != false
        || criteria["linked"] != false
    {
        out.push("La copie ne garde que les résultats affichés ce jour-là.".into())
    }
    let rows = copy["rows"].as_array().map(Vec::as_slice).unwrap_or_default();
    package("copy", "Copie hors connexion".into(), copy["at"].as_i64().unwrap_or(0), field(copy, "base"), out, rows)
}
fn copies(doc: &Value) -> impl Iterator<Item = &Value> {
    doc["snapshots"].as_array().into_iter().flatten().filter(|c| {
        c["at"].is_i64() && c["rows"].as_array().is_some_and(|r| r.iter().any(|r| r["kind"] == "computer"))
    })
}
fn whole(base: &str) -> Value {
    json!({"action":"DirectoryBrowse","op":"list","base":base,"kind":"computer","query":"","prefix":false,"recursive":true})
}
/// Un filtre par paquet de postes : le compte ordinateur, puis le nom DNS complet.
fn filters(hosts: &[&Value]) -> Vec<String> {
    let literal = crate::directory::literal;
    let mut out: Vec<(usize, String)> = Vec::new();
    for host in hosts {
        let full = field(host, "fqdn").trim_end_matches('.');
        let short = [full, field(host, "name")].into_iter().find(|s| !s.is_empty()).unwrap_or("");
        // Un compte ordinateur s’arrête au quinzième caractère du nom.
        let account: String = short.split('.').next().unwrap_or("").chars().take(15).collect();
        if account.is_empty() {
            continue;
        }
        let mut terms = format!("(sAMAccountName={}$)", literal(&account));
        if full.contains('.') && full.chars().count() <= 128 {
            let _ = write!(terms, "(dNSHostName={})", literal(full));
        }
        match out.last_mut() {
            Some((n, s)) if *n < TOGETHER && s.len() + terms.len() <= FILTER => {
                *n += 1;
                s.push_str(&terms)
            }
            _ => out.push((1, terms)),
        }
    }
    out.into_iter().map(|(_, terms)| format!("(|{terms})")).collect()
}

impl State {
    /// Les copies suivent Espace local, les filtres suivent Recherche LDAP avancée.
    pub(crate) fn set_gaps(&mut self, copies: bool, filters: bool) {
        self.gaps.no_copies = !copies;
        self.gaps.no_filters = !filters;
    }
    fn searched(&self) -> Result<Value, String> {
        let r = self
            .current()
            .filter(|r| computers(r))
            .ok_or("La recherche courante ne liste pas d’ordinateurs. Lisez les ordinateurs ou choisissez une copie.")?;
        Ok(package("search", "Recherche courante".into(), r.at, field(&r.request, "base"), limits(&r.request, &r.warning), &r.rows))
    }
    fn live_gaps(&self, base: &str, read: &mut Read) -> Result<Value, String> {
        let request = whole(base);
        let raw = read(&request)?;
        let base = field(&raw, "base").to_owned();
        let (rows, warning) = rows(raw, "list", field(&request, "base"))?;
        Ok(package("read", "Lecture de l’annuaire".into(), desk::now(), &base, limits(&request, &warning), &rows))
    }
    /// Les postes cochés, cherchés un par un dans tout le périmètre. Aucune écriture.
    fn checked(&self, hosts: &[Value], selected: &[usize], read: &mut Read) -> Result<Value, String> {
        let wanted: Vec<_> = selected.iter().filter_map(|i| hosts.get(*i)).collect();
        if wanted.is_empty() || wanted.len() != selected.len() {
            return Err("Cochez d’abord des postes dans Postes.".into());
        }
        let mut data = if self.gaps.no_filters || wanted.len() > TARGETED {
            self.live_gaps("", read)?
        } else {
            let (mut found, mut warnings, mut base) = (BTreeMap::new(), BTreeSet::new(), String::new());
            for ldap in filters(&wanted) {
                let raw = read(&json!({"action":"DirectoryBrowse","op":"list","base":"","kind":"computer","recursive":true,"ldap":ldap}))?;
                base = field(&raw, "base").to_owned();
                let (rows, warning) = rows(raw, "list", "")?;
                if !warning.is_empty() {
                    warnings.insert(warning);
                }
                found.extend(rows.into_iter().map(|r| (field(&r, "id").to_ascii_lowercase(), r)));
            }
            let rows: Vec<_> = found.into_values().collect();
            package("read", String::new(), desk::now(), &base, warnings.into_iter().collect(), &rows)
        };
        data["source"] = json!("hosts");
        data["label"] = json!("Postes cochés");
        data["hosts"] = json!(selected);
        Ok(data)
    }

    pub(super) fn gaps_action(&mut self, op: &str, input: &Value, hosts: &[Value], selected: &[usize], read: &mut Read) -> Data {
        let key = field(input, "key");
        let mut origin = String::new();
        let data = match op {
            "adGaps" => {
                self.gaps.copies = if self.gaps.no_copies {
                    Vec::new()
                } else {
                    // Sans copie lisible, les autres sources restent offertes.
                    let doc = desk::fetch(read).map(|r| r.1).unwrap_or_default();
                    copies(&doc).map(|c| (c["at"].as_i64().unwrap_or(0), field(c, "when").to_owned())).collect()
                };
                let current = self.current().filter(|r| computers(r)).map(mark);
                let follow = self.gaps.data.is_null() || self.gaps.data["source"] == "search";
                match current {
                    Some(m) if follow && m != self.gaps.mark => {
                        origin = m;
                        Some(self.searched()?)
                    }
                    _ => None,
                }
            }
            "adGapsShow" if self.gaps.data.is_object() => {
                origin = self.gaps.mark.clone();
                Some(self.gaps.data.clone())
            }
            "adGapsRead" => {
                let base = if key == "branch" { self.live_branch(self.branch)?.dn.clone() } else { String::new() };
                Some(self.live_gaps(&base, read)?)
            }
            "adGapsHosts" => Some(self.checked(hosts, selected, read)?),
            "adGapsSource" if key == "search" => {
                origin = self.current().map(mark).unwrap_or_default();
                Some(self.searched()?)
            }
            "adGapsSource" => {
                let at: i64 = key.strip_prefix("copy:").and_then(|n| n.parse().ok()).ok_or(STALE)?;
                if self.gaps.no_copies {
                    return Err(STALE.into());
                }
                let doc = desk::fetch(read)?.1;
                let copy = copies(&doc).find(|c| c["at"] == at).ok_or("Cette copie n’existe plus. Rouvrez la vue.")?;
                Some(copied(copy))
            }
            _ => return Err(STALE.into()),
        };
        self.tab = "gaps";
        let mut response = json!({});
        if let Some(data) = data {
            self.gaps.mark = origin;
            response["gaps"] = self.gaps.hold(data);
        }
        Ok(response)
    }

    pub(super) fn gaps_panel(&self, out: &mut String, selected: usize) {
        let view = &self.gaps;
        out.push_str(r#"<section class="card stack ad-gaps"><div><h3>Écarts WAPT / annuaire</h3><p>Compare le parc chargé et les ordinateurs de l’annuaire. Rien n’est modifié. Un ordinateur que votre compte ne peut pas lire n’apparaît pas.</p></div><div class="actions">"#);
        let on = |source: &str| if view.data["source"] == source { "true" } else { "false" };
        let _ = write!(out, r#"<button class="{}" data-op="adGapsRead" aria-pressed="{}">Lire tous les ordinateurs</button>"#,
            if view.data.is_null() { "gradient" } else { "outline" }, on("read"));
        if let Some(b) = self.branches.get(self.branch).filter(|b| self.branch != 0 && b.live) {
            let _ = write!(out, r#"<button class="outline" data-op="adGapsRead" data-key="branch" title="{}">Lire l’unité {}</button>"#, e(&b.dn), e(&b.name));
        }
        if self.current().is_some_and(computers) {
            let _ = write!(out, r#"<button class="outline" data-op="adGapsSource" data-key="search" aria-pressed="{}">Recherche courante</button>"#, on("search"));
        }
        if selected > 0 {
            let _ = write!(out, r#"<button class="outline" data-op="adGapsHosts" aria-pressed="{}">Vérifier les postes cochés · {selected}</button>"#, on("hosts"));
        }
        for (at, _) in &view.copies {
            let _ = write!(out, r#"<button class="outline" data-op="adGapsSource" data-key="copy:{at}" aria-pressed="{}">Copie du {}</button>"#,
                view.data["source"] == "copy" && view.data["at"] == *at, crate::formats::at(&json!(at)));
        }
        out.push_str("</div>");
        if view.data.is_object() {
            let _ = write!(out, r#"<div class="ad-gaps-view" data-key="{}"><p>Les écarts de cette lecture ne sont plus affichés.</p><button class="outline" data-op="adGapsShow">Afficher les écarts</button></div>"#, view.key);
        } else {
            out.push_str(r#"<p class="note">Lisez les ordinateurs de l’annuaire pour voir les écarts. La lecture dure plus longtemps sur un grand domaine et peut être arrêtée.</p>"#);
        }
        out.push_str("</section>");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const BASE: &str = "DC=wxdemo,DC=local";

    fn pc(n: u32, extra: Value) -> Value {
        let mut row = json!({"id":format!("00000000-0000-4000-8000-{n:012}"),"kind":"computer","name":format!("PC-{n}"),"account":format!("PC-{n}$"),
            "dn":format!("CN=PC-{n},OU=Postes,{BASE}"),"dns":format!("pc-{n}.wxdemo.local"),"enabled":true,"os":"Windows 11 Pro"});
        row.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        row
    }
    fn reply(base: &str, rows: Vec<Value>, partial: bool) -> Value {
        json!({"op":"list","base":base,"rows":rows,"partial":partial})
    }
    fn act(s: &mut State, op: &str, key: &str, read: &mut Read) -> Data {
        let mut form = json!({"op":op});
        if !key.is_empty() {
            form["key"] = json!(key)
        }
        s.run(&form, &[], &[], read)
    }

    #[test]
    fn seule_une_lecture_entiere_du_domaine_prouve_une_absence() {
        let mut s = State::default();
        let r = act(&mut s, "adGapsRead", "", &mut |req| {
            assert_eq!((&req["op"], &req["kind"], &req["recursive"], &req["query"]), (&json!("list"), &json!("computer"), &json!(true), &json!("")));
            Ok(reply(BASE, vec![pc(1, json!({})), pc(2, json!({"enabled":false}))], false))
        })
        .unwrap();
        let gaps = &r["gaps"];
        assert_eq!((&gaps["complete"], &gaps["whole"], &gaps["limits"], &gaps["systems"]), (&json!(true), &json!(true), &json!([]), &json!(true)));
        // Ni chemin ni compte brut : la page n’a besoin que d’une identité à rouvrir.
        assert_eq!(gaps["rows"][1], json!({"id":pc(2,json!({}))["id"],"name":"PC-2","dns":"pc-2.wxdemo.local","enabled":false,"days":null,"os":"Windows 11 Pro"}));
        assert!(field(&r, "html").contains(&format!(r#"data-key="{}""#, field(gaps, "key"))));

        for (base, partial, whole) in [(BASE, true, false), ("OU=Site,DC=wxdemo,DC=local", false, true)] {
            let r = act(&mut s, "adGapsRead", "", &mut |_| Ok(reply(base, vec![pc(1, json!({}))], partial))).unwrap();
            assert_eq!((&r["gaps"]["complete"], &r["gaps"]["whole"]), (&json!(false), &json!(whole)), "{base}");
            assert_eq!(r["gaps"]["limits"].as_array().unwrap().len(), 1);
        }
        // Aucun système lisible : inconnu, pas identique.
        let r = act(&mut s, "adGapsRead", "", &mut |_| Ok(reply(BASE, vec![pc(1, json!({"os":""}))], false))).unwrap();
        assert_eq!((&r["gaps"]["complete"], &r["gaps"]["systems"]), (&json!(true), &json!(false)));
        // Une lecture en échec garde la précédente et son numéro.
        let key = s.gaps.key;
        assert!(act(&mut s, "adGapsRead", "", &mut |_| Err("Annuaire injoignable.".into())).is_err());
        assert_eq!(s.gaps.key, key);
        let again = act(&mut s, "adGapsShow", "", &mut |_| panic!("aucune lecture")).unwrap();
        assert_eq!(again["gaps"]["rows"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn la_recherche_courante_dit_ce_qu_elle_laisse_de_cote() {
        let mut s = State::default();
        let vide = act(&mut s, "adGaps", "", &mut |_| Ok(json!({"revision":0,"data":{}}))).unwrap();
        assert!(vide["gaps"].is_null() && field(&vide, "html").contains("Lisez les ordinateurs"));
        for (form, limites) in [
            (json!({"op":"list","kind":"computer","recursive":"1"}), 0),
            (json!({"op":"list","kind":"all"}), 1),
            (json!({"op":"find","kind":"computer","query":"PC-1","recursive":"1"}), 1),
        ] {
            s.run(&json!({"op":"search"}), &[], &[], &mut |_| unreachable!()).unwrap();
            s.run(&form, &[], &[], &mut |_| Ok(reply("", vec![pc(1, json!({}))], false))).unwrap();
            let r = act(&mut s, "adGaps", "", &mut |_| Ok(json!({"revision":0,"data":{}}))).unwrap();
            // Le profil des essais est une unité ou un domaine : ne compter que la recherche.
            let limits = r["gaps"]["limits"].as_array().unwrap();
            assert_eq!(limits.iter().filter(|l| !l.as_str().unwrap().contains("Seule la branche")).count(), limites, "{form}");
            assert_eq!(r["gaps"]["whole"], limites == 0);
        }
        // Rien de neuf : rien n’est renvoyé à la page.
        assert!(act(&mut s, "adGaps", "", &mut |_| Ok(json!({"revision":0,"data":{}}))).unwrap()["gaps"].is_null());
        s.run(&json!({"op":"search"}), &[], &[], &mut |_| unreachable!()).unwrap();
        s.run(&json!({"op":"list","kind":"user"}), &[], &[], &mut |_| Ok(reply("", vec![], false))).unwrap();
        assert!(act(&mut s, "adGapsSource", "search", &mut |_| unreachable!()).is_err());
    }

    #[test]
    fn une_copie_filtree_ou_sans_systeme_le_dit() {
        let search = json!({"op":"list","kind":"computer","recursive":true,"query":""});
        let copy = |at: i64, filter: Value, partial: bool| {
            let mut row = pc(1, json!({}));
            row.as_object_mut().unwrap().remove("os");
            json!({"at":at,"when":"","base":BASE,"partial":partial,"rows":[row],
                "criteria":{"search":search,"filter":filter,"limitedToSelection":false,"linked":false}})
        };
        let doc = json!({"snapshots":[copy(30, json!({}), false), copy(20, json!({"state":"disabled"}), false), copy(10, json!({}), true),
            {"at":5,"rows":[{"kind":"user"}]}]});
        let mut s = State::default();
        let mut read = |_: &Value| Ok(json!({"revision":4,"data":doc}));
        let page = act(&mut s, "adGaps", "", &mut read).unwrap();
        assert_eq!(field(&page, "html").matches(r#"data-key="copy:"#).count(), 3);
        for (at, complete) in [(30, true), (20, false), (10, false)] {
            let r = act(&mut s, "adGapsSource", &format!("copy:{at}"), &mut read).unwrap();
            assert_eq!((&r["gaps"]["complete"], &r["gaps"]["systems"]), (&json!(complete), &json!(false)), "{at}");
        }
        assert!(act(&mut s, "adGapsSource", "copy:99", &mut read).is_err());
        s.set_gaps(false, true);
        assert!(act(&mut s, "adGapsSource", "copy:30", &mut read).is_err());
        assert!(!field(&act(&mut s, "adGaps", "", &mut |_| panic!("cahier fermé")).unwrap(), "html").contains("copy:"));
    }

    #[test]
    fn les_postes_coches_se_cherchent_sans_lire_tout_l_annuaire() {
        let hosts: Vec<_> = (0..200).map(|i| json!({"uuid":format!("u{i}"),"name":format!("PC-{i}"),"fqdn":format!("pc-{i}.wxdemo.local.")})).collect();
        let odd = [json!({"name":"NOM(TRES)LONG-DE-POSTE"}), json!({"name":""})];
        let list = filters(&odd.iter().collect::<Vec<_>>());
        assert_eq!(list, [r"(|(sAMAccountName=NOM\28TRES\29LONG-D$))"]);
        let mut s = State::default();
        let selected: Vec<_> = (0..20).collect();
        let mut asked = Vec::new();
        let r = s
            .run(&json!({"op":"adGapsHosts"}), &hosts, &selected, &mut |req| {
                let ldap = field(req, "ldap");
                crate::directory::validate_ldap_filter(ldap).unwrap();
                asked.push(ldap.to_owned());
                // Une même fiche rendue par deux filtres ne compte qu’une fois.
                Ok(reply(BASE, vec![pc(3, json!({}))], false))
            })
            .unwrap();
        assert_eq!(asked.len(), 3);
        assert!(asked[0].contains("(sAMAccountName=pc-0$)(dNSHostName=pc-0.wxdemo.local)"));
        assert_eq!((&r["gaps"]["hosts"], &r["gaps"]["source"], r["gaps"]["rows"].as_array().unwrap().len()), (&json!(selected), &json!("hosts"), 1));
        assert_eq!(r["gaps"]["complete"], true);
        // Beaucoup de postes, ou pas de filtre permis : une seule lecture entière.
        let all: Vec<_> = (0..200).collect();
        for (list, filters) in [(&all, true), (&selected, false)] {
            s.set_gaps(true, filters);
            let mut n = 0;
            let mut read = |req: &Value| {
                n += 1;
                assert!(req["ldap"].is_null());
                Ok(reply(BASE, vec![pc(3, json!({}))], false))
            };
            s.run(&json!({"op":"adGapsHosts"}), &hosts, list, &mut read).unwrap();
            assert_eq!(n, 1);
        }
        assert!(s.run(&json!({"op":"adGapsHosts"}), &hosts, &[], &mut |_| unreachable!()).is_err());
    }
}
