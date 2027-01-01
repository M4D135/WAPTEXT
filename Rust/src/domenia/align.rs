//! Aligner les groupes directs d’un compte sur un collègue ou sur le modèle de son unité.
//! Rien n’est coché au départ. Chaque écart choisi passe par la série de liens existante.
//! La page n’envoie que des numéros de ligne : comptes et groupes restent ici.
use super::management::identity;
use super::wanted::{barred, sync, Wanted};
use super::*;
use crate::studio::escape as e;

const MODELS: &str = "unitModels";
const MISSING: &str = "Compte de référence introuvable ou résultat incomplet. Indiquez l’identifiant exact d’un utilisateur du périmètre géré.";
const SAME: &str = "Choisissez un autre compte : celui-ci est déjà le compte à aligner.";
const PARTIAL: &str = "Retrait impossible, une liste de groupes est incomplète";
const CHANGED: &str = "Un écart coché a changé depuis la comparaison. Rien n’est parti. Relisez la nouvelle comparaison avant de choisir.";
/// Une série n’en prend pas plus.
const LIMIT: usize = 25;

struct Gap {
    link: Wanted,
    add: bool,
    note: String,
}
impl Gap {
    fn op(&self) -> &'static str {
        if self.add { "groupAdd" } else { "groupRemove" }
    }
    fn key(&self) -> (bool, String, String) {
        (self.add, self.link.dn.to_lowercase(), self.link.expected.to_lowercase())
    }
}

struct Compared {
    reference: Value,
    /// Unité dont la référence est le modèle.
    model: Option<String>,
    when: String,
    same: usize,
    rows: Vec<Gap>,
    alerts: Vec<String>,
}

pub(super) struct Align {
    person: Value,
    /// Modèle de l’unité du compte, ou de la plus proche au-dessus.
    offer: Option<Value>,
    /// Le cahier local garde les modèles. Coupé ou illisible, il ne fait pas croire à une absence.
    book: Option<String>,
    result: Option<Compared>,
}

/// Groupes directs d’une fiche, et ce qui prouve que la liste est entière.
struct Side {
    direct: Vec<String>,
    whole: bool,
    nested: Value,
}
impl Side {
    fn read(card: &Value, read: &mut Read) -> Result<Self, String> {
        let nested = groups::read_paths(card, "groups", read)?;
        let list = |v: &Value| -> Vec<String> { v.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect() };
        let set = |v: &Value| -> BTreeSet<String> { list(v).iter().map(|s| s.to_lowercase()).collect() };
        let whole = !uncertain(card, "groups") && field(card, "localWarning").is_empty() && set(&card["groups"]) == set(&nested["direct"]);
        Ok(Self { direct: list(&card["groups"]), whole, nested })
    }
    fn has(&self, dn: &str) -> bool {
        self.direct.iter().any(|d| d.eq_ignore_ascii_case(dn))
    }
    fn primary(&self, dn: &str) -> bool {
        self.nested["primary"].as_str().is_some_and(|p| p.eq_ignore_ascii_case(dn))
    }
    /// Groupe direct ou principal par lequel ce compte obtient déjà `dn`.
    fn through(&self, dn: &str) -> Option<String> {
        self.nested["paths"].as_array()?.iter().filter_map(Value::as_array).find_map(|p| {
            let last = p.last()?.as_str()?;
            last.eq_ignore_ascii_case(dn).then(|| short(p[0].as_str().unwrap_or("")))
        })
    }
}

fn short(dn: &str) -> String {
    relations::target(dn).map_or_else(|| dn.into(), |(name, _)| name)
}
fn who(row: &Value) -> String {
    format!("{} ({})", field(row, "name"), field(row, "account"))
}

/// Écarts entre le compte et sa référence. Un groupe qui ne se propose pas dit pourquoi.
fn gaps(person: &Side, model: &Side) -> Vec<Gap> {
    let mut out = Vec::new();
    for dn in model.direct.iter().filter(|dn| !person.has(dn)) {
        let refused = barred(dn, &model.nested, "ajouter").or_else(|| person.primary(dn).then(|| "Déjà groupe principal de ce compte".into()));
        let note = person.through(dn).map_or_else(String::new, |via| format!("déjà obtenu par « {via} »"));
        out.push(Gap { link: Wanted::seen(dn, &model.nested, refused.as_deref().unwrap_or("À ajouter")), add: true, note });
    }
    for dn in person.direct.iter().filter(|dn| !model.has(dn)) {
        let refused = barred(dn, &person.nested, "retirer")
            .or_else(|| model.primary(dn).then(|| "Groupe principal de la référence, à garder".into()))
            .or_else(|| model.through(dn).map(|via| format!("La référence l’obtient par « {via} », à garder")))
            .or_else(|| (!person.whole || !model.whole).then(|| PARTIAL.into()));
        out.push(Gap { link: Wanted::seen(dn, &person.nested, refused.as_deref().unwrap_or("À retirer")), add: false, note: String::new() });
    }
    out.sort_by_cached_key(|g| (!g.add, !g.link.open(), g.link.name().to_lowercase()));
    out
}

/// Modèle de l’unité la plus proche. Une unité sans modèle ne propose rien.
fn nearest(doc: &Value, dn: &str) -> Option<Value> {
    let models = doc[MODELS].as_array()?;
    let mut unit = crate::directory::split_dn(dn).map(|(_, parent)| parent);
    while let Some(here) = unit {
        if let Some(found) = models.iter().find(|m| field(m, "unit").eq_ignore_ascii_case(here)) {
            return Some(found.clone());
        }
        unit = crate::directory::split_dn(here).map(|(_, parent)| parent);
    }
    None
}

impl Compared {
    /// Les résultats obtenus survivent à une nouvelle comparaison avec la même référence.
    fn follow(&mut self, old: Self) {
        if old.reference["id"] != self.reference["id"] {
            return;
        }
        for was in old.rows.into_iter().filter(|g| !g.link.when.is_empty()) {
            let doubt = matches!(was.link.state.as_str(), "Vérifié" | "Retiré et vérifié" | "À contrôler");
            match self.rows.iter_mut().find(|g| g.key() == was.key()) {
                // Un changement vérifié dont l’écart se lit encore n’est ni fait ni à refaire.
                Some(g) if doubt => {
                    g.link = was.link;
                    g.link.state = "À contrôler".into();
                }
                Some(g) if g.link.open() => g.link = was.link,
                Some(_) => (),
                // Un refus ou un lien passé ne reste sélectionnable que si
                // le nouvel état confirme encore cet écart dans le même sens.
                None if was.link.open() => {
                    let mut history = was;
                    history.link.state.push_str(", écart non retrouvé à la relecture");
                    self.rows.push(history);
                }
                None => self.rows.push(was),
            }
        }
    }
}

pub(super) fn handles(op: &str) -> bool {
    op.starts_with("align")
}

impl State {
    /// Fiche d’un utilisateur désigné par son GUID, sans changer l’écran.
    fn user_by_id(id: &str, read: &mut Read) -> Data {
        match listed::by_id("user", id, read)? {
            Some(one) => reread(&one, read),
            None => Err("Le compte de référence n’existe plus dans le périmètre géré. Choisissez-en un autre.".into()),
        }
    }

    fn align_book(&self, dn: &str, read: &mut Read) -> (Option<Value>, Option<String>) {
        if self.gaps.copies_off() {
            return (None, Some("Modèles d’unité indisponibles : l’espace local est coupé dans les réglages.".into()));
        }
        match desk::fetch(read) {
            Ok((_, doc)) => (nearest(&doc, dn), None),
            Err(reason) => (None, Some(format!("Modèles d’unité non lus : {reason}"))),
        }
    }

    /// Compare la fiche ouverte à `reference`. Une lecture refusée garde l’ancien résultat.
    fn compared(&mut self, reference: &Value, model: Option<String>, read: &mut Read) -> Result<Compared, String> {
        let card = self.detail.clone().ok_or(REREAD)?;
        if field(reference, "id").eq_ignore_ascii_case(field(&card, "id")) {
            return Err(SAME.into());
        }
        let (person, other) = (Side::read(&card, read)?, Side::read(reference, read)?);
        let mut alerts = Vec::new();
        for (side, name) in [(&person, "du compte à aligner"), (&other, "de la référence")] {
            if !side.whole {
                alerts.push(format!("La liste des groupes {name} est incomplète, ou rien ne prouve qu’elle est entière. Aucun retrait n’est proposé."));
            }
        }
        if other.nested["limited"] == true || other.nested["partial"] != false {
            alerts.push("Les groupes hérités de la référence ne sont pas tous lisibles. Avant un retrait, vérifiez qu’elle n’obtient pas ce groupe autrement.".into());
        }
        Ok(Compared {
            reference: identity(reference),
            model,
            when: stamp(),
            same: person.direct.iter().filter(|dn| other.has(dn)).count(),
            rows: gaps(&person, &other),
            alerts,
        })
    }

    fn align_open(&mut self, read: &mut Read) -> Result<(), String> {
        let old = self.recovery_object().filter(|r| r["kind"] == "user").ok_or(REREAD)?;
        if let Some(a) = self.align.as_ref().filter(|a| a.result.is_some() && a.person["id"] != old["id"]) {
            return Err(format!("Un autre alignement est ouvert : {}. Fermez-le avant d’en ouvrir un autre.", field(&a.person, "name")));
        }
        self.details(read)?;
        let person = identity(self.detail.as_ref().ok_or(REREAD)?);
        if person["id"] != old["id"] {
            return Err(REREAD.into());
        }
        let (offer, book) = self.align_book(field(&person, "dn"), read);
        let result = self.align.take().and_then(|a| a.result);
        self.align = Some(Align { person, offer, book, result });
        Ok(())
    }

    fn align_with(&mut self, input: &Value, read: &mut Read) -> Result<(), String> {
        let a = self.align.as_ref().ok_or(STALE)?;
        let id = field(&a.person, "id").to_owned();
        self.series_free(&id)?;
        let (reference, model) = match field(input, "key") {
            "model" => {
                let offer = a.offer.clone().ok_or(STALE)?;
                (Self::user_by_id(field(&offer, "id"), read)?, Some(field(&offer, "unit").to_owned()))
            }
            "again" => {
                let old = a.result.as_ref().ok_or(STALE)?;
                let (id, model) = (field(&old.reference, "id").to_owned(), old.model.clone());
                (Self::user_by_id(&id, read)?, model)
            }
            "" => {
                let typed = field(input, "account").trim();
                let login = relations::account(typed).filter(|_| typed.chars().count() <= 256).ok_or(MISSING)?;
                (arrival::by_account(&login, MISSING, read)?, None)
            }
            _ => return Err(STALE.into()),
        };
        self.open_user(&id, read)?;
        let mut fresh = self.compared(&reference, model, read)?;
        let a = self.align.as_mut().ok_or(STALE)?;
        a.person = identity(self.detail.as_ref().ok_or(REREAD)?);
        if let Some(old) = a.result.take() {
            fresh.follow(old);
        }
        a.result = Some(fresh);
        Ok(())
    }

    /// Depuis la comparaison de deux fiches : A s’aligne sur B.
    fn align_pair(&mut self, read: &mut Read) -> Result<(), String> {
        let [Some(a), Some(b)] = &self.pair else { return Err(STALE.into()) };
        if self.tab != "comparison" || a["kind"] != "user" || b["kind"] != "user" {
            return Err(STALE.into());
        }
        let (person, reference) = (field(a, "id").to_owned(), field(b, "id").to_owned());
        if person.eq_ignore_ascii_case(&reference) {
            return Err(SAME.into());
        }
        let reference = Self::user_by_id(&reference, read)?;
        self.open_user(&person, read)?;
        self.align_open(read)?;
        let mut fresh = self.compared(&reference, None, read)?;
        let align = self.align.as_mut().ok_or(STALE)?;
        if let Some(old) = align.result.take() {
            fresh.follow(old);
        }
        align.result = Some(fresh);
        Ok(())
    }

    /// Les deux comptes se relisent, puis seuls les écarts cochés et toujours proposés
    /// entrent dans la série. Aucun lien n’est modifié ici.
    fn align_prepare(&mut self, input: &Value, read: &mut Read) -> Data {
        let old = self.align.as_ref().and_then(|a| a.result.as_ref()).ok_or(STALE)?;
        let mut chosen = BTreeSet::new();
        for (key, value) in input.as_object().ok_or(STALE)?.iter().filter(|(k, _)| *k != "op") {
            let row = key.get(1..).and_then(|n| n.parse::<usize>().ok()).and_then(|i| old.rows.get(i));
            let row = row.filter(|g| value == "1" && g.link.open() && key.starts_with(if g.add { 'a' } else { 'r' })).ok_or(STALE)?;
            chosen.insert(row.key());
        }
        if chosen.is_empty() {
            return Err("Cochez au moins un groupe.".into());
        }
        if chosen.len() > LIMIT {
            return Err(format!("{LIMIT} groupes au plus par série. Décochez-en, vous reprendrez ensuite."));
        }
        self.align_with(&json!({"key":"again"}), read)?;
        let mut align = self.align.take().ok_or(STALE)?;
        let rows = align.result.as_mut().map(|r| &mut r.rows).ok_or(STALE)?;
        if rows.iter().filter(|g| g.link.open() && chosen.contains(&g.key())).count() != chosen.len() {
            self.align = Some(align);
            return Ok(json!({"message":CHANGED,"verified":false}));
        }
        let links = rows.iter_mut().filter(|g| chosen.contains(&g.key())).map(|g| {
            let op = g.op();
            (&mut g.link, op)
        });
        let result = self.queue_links(links, "groupAlign", read);
        self.align = Some(align);
        self.sync_align();
        result.map(|_| json!({}))
    }

    pub(super) fn sync_align(&mut self) {
        let Some(a) = self.align.as_mut() else { return };
        let Some(r) = a.result.as_mut() else { return };
        for op in ["groupAdd", "groupRemove"] {
            let rows = r.rows.iter_mut().filter(|g| g.op() == op).map(|g| &mut g.link);
            sync(rows, &self.link_batch, field(&a.person, "id"), op);
        }
    }

    /// Garde ou retire le compte modèle d’une unité, dans l’espace local de ce profil.
    fn align_model(&mut self, keep: bool, read: &mut Read) -> Data {
        let a = self.align.as_ref().ok_or(STALE)?;
        if self.gaps.copies_off() {
            return Err("L’espace local est coupé dans les réglages.".into());
        }
        let dn = field(&a.person, "dn").to_owned();
        let unit = if keep {
            crate::directory::split_dn(&dn).ok_or(STALE)?.1.to_owned()
        } else {
            field(a.offer.as_ref().ok_or(STALE)?, "unit").to_owned()
        };
        let reference = a.result.as_ref().map(|r| r.reference.clone());
        let (revision, mut doc) = desk::fetch(read)?;
        let mut models = doc[MODELS].as_array().cloned().unwrap_or_default();
        models.retain(|m| !field(m, "unit").eq_ignore_ascii_case(&unit));
        if keep {
            let r = reference.ok_or(STALE)?;
            if models.len() >= 200 {
                return Err("200 modèles au plus. Retirez-en un avant d’en garder un autre.".into());
            }
            models.push(json!({"unit":unit,"id":r["id"],"name":r["name"],"account":r["account"]}));
        }
        doc[MODELS] = json!(models);
        desk::store(read, revision, &doc)?;
        let offer = nearest(&doc, &dn);
        if let Some(a) = self.align.as_mut() {
            a.offer = offer;
            if let Some(r) = a.result.as_mut() {
                r.model = (keep).then_some(unit.clone());
            }
        }
        let unit = relations::unit(&format!("CN=x,{unit}"));
        Ok(json!({"message":if keep { format!("Modèle gardé pour l’unité « {unit} ». L’annuaire n’a pas changé.") } else { format!("L’unité « {unit} » n’a plus de modèle. L’annuaire n’a pas changé.") }}))
    }

    pub(super) fn align_action(&mut self, op: &str, input: &Value, read: &mut Read) -> Data {
        let size = input.as_object().map_or(0, |o| o.len());
        let extra = op == "alignRead" && (input.get("key").is_some() || input.get("account").is_some());
        if op != "alignPrepare" && size != 1 + usize::from(extra) {
            return Err(STALE.into());
        }
        match op {
            "alignOpen" => self.align_open(read)?,
            "alignPair" => self.align_pair(read)?,
            "alignRead" => self.align_with(input, read)?,
            "alignPrepare" => return self.align_prepare(input, read),
            "alignModelKeep" | "alignModelDrop" => return self.align_model(op == "alignModelKeep", read),
            "alignReport" => return Ok(json!({"export":self.align.as_ref().and_then(Align::report).ok_or(STALE)?})),
            "alignClose" => self.align = None,
            _ => return Err(STALE.into()),
        }
        Ok(json!({}))
    }

    /// Entrée depuis la fiche d’un utilisateur.
    pub(super) fn align_button(&self, out: &mut String, row: &Value) {
        if row["kind"] == "user" {
            out.push_str(r#"<div class="actions ad-align-start"><button class="outline" data-op="alignOpen">Aligner ses groupes</button><small>Compare à un collègue ou au modèle de l’unité. Ne modifie rien.</small></div>"#);
        }
    }

    pub(super) fn align_panel(&self, out: &mut String) {
        let Some(a) = self.align.as_ref().filter(|_| self.edit_plan.is_none()) else { return };
        let _ = write!(
            out,
            r#"<section class="card ad-align" aria-label="Alignement des groupes"><div class="between"><h2 tabindex="-1">Aligner les groupes · {}</h2><button class="link" data-op="alignClose">Fermer</button></div><p>{} · <small class="mono">{}</small></p><div class="actions ad-align-choice"><form class="actions"><label class="field"><span>Identifiant du compte de référence</span><input name="account" maxlength="256" required autocomplete="off" spellcheck="false" placeholder="prenom.nom"></label><button class="outline" data-op="alignRead">Comparer à ce compte</button></form>"#,
            e(field(&a.person, "name")),
            e(field(&a.person, "account")),
            e(&relations::unit(field(&a.person, "dn")))
        );
        if let Some(m) = &a.offer {
            let _ = write!(
                out,
                r#"<div class="ad-align-model"><p><strong>Modèle de l’unité « {} »</strong><br>{}</p><div class="actions"><button class="outline" data-op="alignRead" data-key="model">Comparer au modèle</button><button class="link" data-op="alignModelDrop">Ne plus utiliser ce modèle</button></div></div>"#,
                e(&relations::unit(&format!("CN=x,{}", field(m, "unit")))),
                e(&who(m))
            );
        }
        out.push_str("</div>");
        if let Some(text) = &a.book {
            let _ = write!(out, r#"<p class="note">{}</p>"#, e(text));
        }
        if let Some(r) = &a.result {
            r.render(out, field(&a.person, "dn"), a.offer.as_ref(), a.book.is_none());
        }
        out.push_str("</section>");
    }
}

impl Align {
    fn report(&self) -> Option<String> {
        let r = self.result.as_ref()?;
        let mut out = format!(
            "Alignement des groupes\r\nCompte : {}\r\nRéférence : {}{}\r\nComparaison du {}\r\nGroupes directs communs : {}\r\n",
            who(&self.person),
            who(&r.reference),
            r.model.as_ref().map_or_else(String::new, |unit| format!(", modèle de l’unité {}", relations::unit(&format!("CN=x,{unit}")))),
            crate::formats::plain(&r.when),
            r.same
        );
        for text in &r.alerts {
            let _ = write!(out, "À savoir : {text}\r\n");
        }
        for (add, title) in [(true, "Présents chez la référence seulement"), (false, "Présents chez ce compte seulement")] {
            let _ = write!(out, "\r\n{title}\r\n");
            for g in r.rows.iter().filter(|g| g.add == add) {
                let when = if g.link.when.is_empty() { String::new() } else { format!(", {}", crate::formats::plain(&g.link.when)) };
                let note = if g.note.is_empty() { String::new() } else { format!(" ({})", g.note) };
                let _ = write!(out, "   - {} : {}{note}{when}\r\n", g.link.name(), g.link.state);
            }
        }
        Some(out)
    }
}

impl Compared {
    fn render(&self, out: &mut String, person: &str, offer: Option<&Value>, book: bool) {
        let _ = write!(
            out,
            r#"<div class="between"><h3>Comparé à {}</h3><button class="outline" data-op="alignRead" data-key="again">Relire la comparaison</button></div><p>Lu le {} · {} en commun. Seuls les groupes directs se comparent. Rien n’est coché au départ.</p>"#,
            e(&who(&self.reference)),
            crate::formats::text(&self.when),
            match self.same {
                0 => "aucun groupe direct".into(),
                1 => "un groupe direct".into(),
                n => format!("{n} groupes directs"),
            }
        );
        for text in &self.alerts {
            let _ = write!(out, r#"<p class="ws-alert">{}</p>"#, e(text));
        }
        out.push_str(r#"<form class="ad-align-form"><div class="ad-align-lists">"#);
        for (add, title, none) in [
            (true, "Chez la référence seulement", "Aucun groupe à ajouter."),
            (false, "Chez ce compte seulement", "Aucun groupe à retirer."),
        ] {
            let count = self.rows.iter().filter(|g| g.add == add).count();
            let class = if add { "ad-align-add" } else { "ad-align-remove" };
            let _ = write!(out, r#"<div class="{class}" role="group" aria-label="{title}"><h4>{title} · {count}</h4>"#);
            if count == 0 {
                let _ = write!(out, "<p>{none}</p>");
            }
            out.push_str("<ul>");
            for (i, g) in self.rows.iter().enumerate().filter(|(_, g)| g.add == add) {
                let mut detail = g.link.state.clone();
                if !g.note.is_empty() {
                    let _ = write!(detail, ", {}", g.note);
                }
                let (name, dn, detail) = (e(&g.link.name()).to_string(), e(&g.link.dn).to_string(), e(&detail).to_string());
                if g.link.open() {
                    let _ = write!(
                        out,
                        r#"<li><label title="{dn}"><input type="checkbox" name="{}{i}" value="1"><span><strong>{name}</strong><small>{detail}</small></span></label></li>"#,
                        if add { 'a' } else { 'r' }
                    );
                } else {
                    let _ = write!(out, r#"<li class="ad-align-closed" title="{dn}"><strong>{name}</strong><small>{detail}</small></li>"#);
                }
            }
            out.push_str("</ul></div>");
        }
        out.push_str("</div>");
        if self.rows.iter().any(|g| g.link.open()) {
            out.push_str(r#"<div class="actions ad-link-batch"><button class="soft" data-op="alignPrepare">Préparer les groupes cochés, un par un</button><small>Chaque groupe se relit et se confirme seul.</small></div>"#);
        }
        out.push_str(r#"</form><div class="actions"><button class="outline" data-op="alignReport">Exporter la comparaison</button>"#);
        let unit = crate::directory::split_dn(person).map_or("", |(_, unit)| unit);
        let kept = offer.is_some_and(|m| field(m, "unit").eq_ignore_ascii_case(unit) && m["id"] == self.reference["id"]);
        if book && !kept {
            let _ = write!(
                out,
                r#"<button class="outline ad-align-model" data-op="alignModelKeep">Garder {} comme modèle de « {} »</button>"#,
                e(field(&self.reference, "name")),
                e(&relations::unit(person))
            );
        }
        out.push_str("</div>");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dn(name: &str) -> String {
        format!("CN={name},OU=Essai,{}", crate::enterprise::active().scope)
    }
    fn side(direct: &[&str], paths: &[&[&str]], primary: &str) -> Side {
        let paths: Vec<Vec<String>> = paths.iter().map(|p| p.iter().map(|n| dn(n)).collect()).collect();
        let verified: Vec<_> = direct.iter().map(|n| json!({"dn":dn(n),"id":n,"privileged":*n=="Protégé","adminMarker":false})).collect();
        Side { direct: direct.iter().map(|n| dn(n)).collect(), whole: true, nested: json!({"paths":paths,"primary":dn(primary),"verified":verified}) }
    }
    fn states(rows: &[Gap]) -> Vec<(bool, String, String)> {
        rows.iter().map(|g| (g.add, g.link.name(), g.link.state.clone())).collect()
    }

    #[test]
    fn chaque_ecart_dit_ce_qui_se_propose_et_pourquoi() {
        let person = side(&["Commun", "En trop", "Hérité", "Principal B"], &[&["Commun", "Obtenu"]], "Principal A");
        let model = side(&["Commun", "Manquant", "Obtenu", "Protégé", "Principal A", "Relais"], &[&["Relais", "Hérité"]], "Principal B");
        let rows = gaps(&person, &model);
        let got = states(&rows);
        for (add, name, state) in [
            (true, "Manquant", "À ajouter"),
            (true, "Obtenu", "À ajouter"),
            (true, "Protégé", "Groupe protégé, à ajouter hors de la console"),
            (true, "Relais", "Appartient à un autre groupe, à ajouter hors de la console"),
            (true, "Principal A", "Déjà groupe principal de ce compte"),
            (false, "En trop", "À retirer"),
            (false, "Hérité", "La référence l’obtient par « Relais », à garder"),
            (false, "Principal B", "Groupe principal de la référence, à garder"),
        ] {
            assert!(got.contains(&(add, name.into(), state.into())), "{name} : {got:?}");
        }
        assert_eq!(got.len(), 8);
        assert_eq!(rows.iter().find(|g| g.link.name() == "Obtenu").unwrap().note, "déjà obtenu par « Commun »");
    }

    #[test]
    fn une_liste_incomplete_interdit_tout_retrait_pas_les_ajouts() {
        for blind in 0..2 {
            let mut sides = [side(&["En trop"], &[], "P"), side(&["Manquant"], &[], "P")];
            sides[blind].whole = false;
            let rows = gaps(&sides[0], &sides[1]);
            assert_eq!(states(&rows), vec![(true, "Manquant".into(), "À ajouter".into()), (false, "En trop".into(), PARTIAL.into())]);
            assert!(!rows[1].link.open());
        }
    }

    #[test]
    fn le_modele_vient_de_l_unite_la_plus_proche() {
        let doc = json!({MODELS:[{"unit":"OU=Site,DC=a","id":"site"},{"unit":"OU=Accueil,OU=Site,DC=a","id":"accueil"}]});
        let id = |dn: &str| nearest(&doc, dn).map(|m| field(&m, "id").to_owned());
        assert_eq!(id("CN=A,OU=accueil,OU=Site,DC=a").as_deref(), Some("accueil"));
        assert_eq!(id("CN=A,OU=Autre,OU=Site,DC=a").as_deref(), Some("site"));
        assert_eq!(id("CN=A,OU=Ailleurs,DC=a"), None);
        assert_eq!(nearest(&json!({}), "CN=A,OU=Site,DC=a"), None);
    }

    #[test]
    fn un_resultat_obtenu_survit_a_la_relecture_de_la_meme_reference() {
        let compared = |id: &str, rows: Vec<Gap>| Compared { reference: json!({"id":id}), model: None, when: stamp(), same: 0, rows, alerts: vec![] };
        let done = |name: &str, state: &str| {
            let mut g = Gap { link: Wanted::new(&dn(name), ""), add: true, note: String::new() };
            g.link.settle(state);
            g
        };
        let old = || vec![done("Fait", "Vérifié"), done("Revenu", "Vérifié"), done("Refus", "Refusé")];
        let fresh = || ["Revenu", "Refus", "Neuf"].map(|n| Gap { link: Wanted::new(&dn(n), "À ajouter"), add: true, note: String::new() }).into();
        let mut now = compared("a", fresh());
        now.follow(compared("a", old()));
        let got: BTreeMap<_, _> = now.rows.iter().map(|g| (g.link.name(), g.link.state.as_str())).collect();
        assert_eq!(got, BTreeMap::from([("Fait".into(), "Vérifié"), ("Revenu".into(), "À contrôler"), ("Refus".into(), "Refusé"), ("Neuf".into(), "À ajouter")]));
        let align = Align { person: json!({"id":"p","name":"Zoé","account":"zoe"}), offer: None, book: None, result: Some(now) };
        let text = align.report().unwrap();
        assert!(text.contains("Compte : Zoé (zoe)") && text.contains("- Fait : Vérifié, ") && text.contains("- Neuf : À ajouter\r\n"), "{text}");
        let mut other = compared("b", fresh());
        other.follow(compared("a", old()));
        assert!(other.rows.iter().all(|g| g.link.state == "À ajouter"));
    }
}
