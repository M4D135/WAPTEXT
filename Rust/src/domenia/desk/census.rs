//! Recensement à la demande. Une unité par étape, dans la branche choisie.
//! La file et ses résultats sont enregistrés ensemble dans l’espace protégé.
//! Aucune cible, expression LDAP ou identité n’est acceptée depuis le DOM.
use super::*;
pub(super) mod reconcile;
mod shared;
use crate::directory::{group_lifecycle::guid, split_dn};

const MAX_UNITS: usize = 64;
const MAX_ITEMS: usize = 2_000;
const CHANGED: &str =
    "L’unité a changé ou n’est plus visible. Vérifiez son identité dans l’explorateur.";
const SELECT: &str =
    "Sélectionnez l’unité de départ dans l’explorateur pour reprendre le recensement.";

fn direct_child(dn: &str, parent: &str) -> bool {
    split_dn(dn).is_some_and(|(_, p)| p.eq_ignore_ascii_case(parent))
}

fn within(dn: &str, base: &str) -> bool {
    let mut next = dn;
    for _ in 0..MAX_UNITS {
        if next.eq_ignore_ascii_case(base) {
            return true;
        }
        let Some((_, parent)) = split_dn(next) else {
            break;
        };
        next = parent;
    }
    false
}

fn unit(dn: &str, id: &str, name: &str) -> Value {
    json!({"dn":dn,"id":id.to_ascii_lowercase(),"name":name})
}

fn open(branch: &Branch) -> Data {
    if branch.dn.is_empty() || !guid(&branch.guid) {
        return Err(SELECT.into());
    }
    Ok(json!({
        "units":[unit(&branch.dn, &branch.guid, &branch.name)],
        "cursor":0, "rows":[], "started":now(), "partial":false, "done":false
    }))
}

fn tree(read: &mut Read, base: &str) -> Result<(Vec<Value>, String), String> {
    rows(
        read(&json!({"action":"DirectoryBrowse","op":"tree","base":base}))?,
        "tree",
        base,
    )
}

// Le DN peut désigner une unité recréée depuis l'étape précédente. Retrouver
// son GUID chez le parent avant de lire ses seuls enfants directs.
pub(super) fn verify_unit(read: &mut Read, dn: &str, id: &str) -> Result<(), String> {
    let (_, parent) = split_dn(dn).ok_or(STALE)?;
    let (siblings, warning) = tree(read, parent)?;
    if !warning.is_empty() {
        return Err("Lecture partielle du parent. L’identité de l’unité reste à vérifier.".into());
    }
    let mut found = siblings
        .iter()
        .filter(|r| field(r, "dn").eq_ignore_ascii_case(dn));
    if !found
        .next()
        .is_some_and(|r| field(r, "id").eq_ignore_ascii_case(id))
        || found.next().is_some()
    {
        return Err(CHANGED.into());
    }
    Ok(())
}

fn read_unit(c: &mut Value, i: usize, read: &mut Read) -> Result<(), String> {
    let current = &c["units"][i];
    let dn = field(current, "dn");
    let id = field(current, "id");
    if !guid(id) || !within(dn, field(&c["units"][0], "dn")) {
        return Err(STALE.into());
    }
    if i != 0 {
        // La sélection affichée peut dater d’une autre session, même si
        // le conteneur suivant est encore visible sous le même chemin.
        let first = &c["units"][0];
        verify_unit(read, field(first, "dn"), field(first, "id"))?;
    }
    verify_unit(read, dn, id)?;
    let (children, warning) = tree(read, dn)?;
    let (objects, object_warning) = rows(
        read(&json!({
            "action":"DirectoryBrowse","op":"list","base":dn,"kind":"all",
            "query":"","prefix":false,"recursive":false
        }))?,
        "list",
        dn,
    )?;

    let units = list(c, "units");
    let items = list(c, "rows");
    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    for row in units.iter().chain(items) {
        ids.insert(field(row, "id").to_ascii_lowercase());
        names.insert(field(row, "dn").to_lowercase());
    }
    let mut next = Vec::new();
    let mut additions = Vec::new();
    let mut repeated = 0;
    let mut omitted_units = 0;
    let mut omitted_items = 0;
    for (subunit, row) in children
        .iter()
        .map(|r| (true, r))
        .chain(objects.iter().map(|r| (false, r)))
    {
        let path = field(row, "dn");
        let guid_text = field(row, "id");
        if !guid(guid_text) || !direct_child(path, dn) || field(row, "name").is_empty() {
            return Err(INVALID.into());
        }
        if !ids.insert(guid_text.to_ascii_lowercase()) || !names.insert(path.to_lowercase()) {
            repeated += 1;
        } else if subunit {
            if units.len() + next.len() == MAX_UNITS {
                omitted_units += 1;
            } else {
                next.push(unit(path, guid_text, field(row, "name")));
            }
        } else if items.len() + additions.len() == MAX_ITEMS {
            omitted_items += 1;
        } else {
            additions.push(project_copy(row));
        }
    }

    let mut alerts = Vec::new();
    if !warning.is_empty() || !object_warning.is_empty() {
        alerts.push("lecture partielle du serveur".to_owned());
    }
    if repeated > 0 {
        alerts.push(format!("{repeated} identités ou chemins répétés"));
    }
    if omitted_units > 0 {
        alerts.push(format!("{omitted_units} branches hors plafond"));
    }
    if omitted_items > 0 {
        alerts.push(format!("{omitted_items} objets hors plafond"));
    }
    let n = additions.len();
    c["units"].as_array_mut().ok_or(STALE)?.extend(next);
    c["rows"].as_array_mut().ok_or(STALE)?.extend(additions);
    c["units"][i]["count"] = json!(n);
    c["units"][i]["at"] = json!(now());
    if !alerts.is_empty() {
        c["units"][i]["warning"] = json!(alerts.join(" · "));
        c["partial"] = json!(true);
    }
    Ok(())
}

fn advance(c: &mut Value, branch: &Branch, read: &mut Read, skip: bool) -> Result<(), String> {
    let first = &c["units"][0];
    if !field(first, "dn").eq_ignore_ascii_case(&branch.dn)
        || !guid(&branch.guid)
        || !field(first, "id").eq_ignore_ascii_case(&branch.guid)
    {
        return Err(SELECT.into());
    }
    let i = c["cursor"].as_u64().ok_or(STALE)? as usize;
    if c["done"] != false
        || i >= list(c, "units").len()
        || list(c, "units").len() > MAX_UNITS
        || !c["rows"].is_array()
        || list(c, "rows").len() >= MAX_ITEMS
    {
        return Err(STALE.into());
    }
    if skip {
        if i == 0 {
            return Err(STALE.into());
        }
        c["units"][i]["warning"] = json!("branche ignorée par l’opérateur");
        c["partial"] = json!(true);
    } else {
        read_unit(c, i, read)?;
    }
    c["cursor"] = json!(i + 1);
    if list(c, "units").len() == i + 1 {
        c["done"] = json!(true);
    } else if list(c, "rows").len() == MAX_ITEMS {
        c["partial"] = json!(true);
        c["done"] = json!(true);
    }
    Ok(())
}

impl State {
    pub(super) fn census_action(
        &mut self,
        doc: &mut Value,
        op: &str,
        prior: Pending,
        read: &mut Read,
    ) -> Result<(bool, String, Pending), String> {
        let c = &doc["census"];
        if op != "deskCensusStart" && !c.is_object() {
            return Err(STALE.into());
        }
        let count = list(c, "rows").len();
        let notice = match op {
            "deskCensusStart" | "deskCensusResume" | "deskCensusSkip" => {
                let preferred = self.desk.census_scope(doc)?;
                let b = match &preferred {
                    Some(branch) => branch,
                    None => self.live_branch(self.branch)?,
                };
                if op == "deskCensusStart" {
                    if !doc["snapshots"][0]["review"].is_null() {
                        return Err("Terminez ou arrêtez la file de relecture avant de recenser une nouvelle branche.".into());
                    }
                    if !c.is_null() {
                        return Err(
                            "Un recensement est déjà en cours ou en attente de classement.".into(),
                        );
                    }
                    doc["census"] = open(b)?;
                }
                let timer = std::time::Instant::now();
                advance(&mut doc["census"], b, read, op == "deskCensusSkip")?;
                if op != "deskCensusSkip" {
                    let cursor = doc["census"]["cursor"].as_u64().ok_or(STALE)? as usize;
                    let partial = !field(&doc["census"]["units"][cursor - 1], "warning").is_empty();
                    prepend(
                        doc,
                        "measurements",
                        json!({"family":"scan","ms":timer.elapsed().as_millis() as u64,"at":now(),"ok":true,"partial":partial}),
                        500,
                    )?;
                }
                "Étape enregistrée dans l’espace local."
            }
            "deskCensusClear" => {
                return Ok((
                    false,
                    String::new(),
                    Some((
                        "deskCensusClearApply",
                        json!({
                            "preview":format!("Abandonner le recensement et ses {count} objets locaux ? Les copies déjà classées seront conservées.")
                        }),
                    )),
                ));
            }
            "deskCensusClearApply" => {
                consume(prior, op)?;
                doc.as_object_mut().ok_or(INVALID)?.remove("census");
                "Recensement local effacé. Aucun changement dans l’annuaire."
            }
            "deskCensusSave" if c["done"] == true && count > 0 => {
                let state = if c["partial"] == true {
                    "partiel"
                } else {
                    "terminé"
                };
                let retention = if list(doc, "snapshots").len() >= 3 {
                    " La copie la plus ancienne sera retirée."
                } else {
                    ""
                };
                return Ok((
                    false,
                    String::new(),
                    Some((
                        "deskCensusSaveApply",
                        json!({
                            "preview":format!("Classer le recensement {state} de {count} objets comme nouvelle copie hors connexion ?{retention}\n{}",field(&c["units"][0],"dn"))
                        }),
                    )),
                ));
            }
            "deskCensusSaveApply" if c["done"] == true && count > 0 => {
                consume(prior, op)?;
                let mut c = doc
                    .as_object_mut()
                    .ok_or(STALE)?
                    .remove("census")
                    .ok_or(STALE)?;
                let rows = c["rows"].take();
                let snap = json!({
                    "at": c["started"], "latest": c["last"], "base":c["units"][0]["dn"], "units":c["units"], "rows":rows,
                    "partial":c["partial"] != false, "when":format!("du {} au {}",date(&c["started"]),date(&c["last"]))
                });
                prepend(doc, "snapshots", snap, 3)?;
                self.desk.page = 0;
                self.desk.text.clear();
                self.desk.detail = None;
                "Recensement classé dans les copies hors connexion."
            }
            _ => return Err(STALE.into()),
        };
        if doc["census"].is_object() {
            doc["census"]["last"] = json!(now());
        }
        Ok((true, notice.into(), None))
    }
}

// Seul un recensement classé conserve les identités des unités. Aucune
// requête de recherche ne peut ainsi devenir une copie complète par erreur.
fn refresh(snap: &Value, n: usize, branch: &Branch, read: &mut Read) -> Data {
    let units = list(snap, "units");
    let source = units.get(n).ok_or(STALE)?;
    let base = field(snap, "base");
    let dn = field(source, "dn");
    if !base.eq_ignore_ascii_case(&branch.dn)
        || !guid(&branch.guid)
        || !field(&units[0], "id").eq_ignore_ascii_case(&branch.guid)
        || !field(&units[0], "dn").eq_ignore_ascii_case(base)
        || !within(dn, base)
        || units.len() > MAX_UNITS
    {
        return Err(SELECT.into());
    }
    let timer = std::time::Instant::now();
    if n != 0 {
        verify_unit(read, base, &branch.guid)?;
    }
    let mut local = json!({"units":[unit(dn,field(source,"id"),field(source,"name"))],"rows":[],"partial":false});
    read_unit(&mut local, 0, read)?;
    if local["partial"] != false {
        return Err("Lecture incomplète. Copie conservée. Relancez cette unité après vérification des accès et plafonds.".into());
    }
    let children = |u: &[Value]| {
        u.iter()
            .filter(|v| direct_child(field(v, "dn"), dn))
            .map(|v| {
                (
                    field(v, "dn").to_lowercase(),
                    field(v, "id").to_ascii_lowercase(),
                )
            })
            .collect::<BTreeSet<_>>()
    };
    if children(units) != children(list(&local, "units")) {
        return Err(
            "Les sous-unités ont changé. Copie conservée. Lancez un recensement de la branche."
                .into(),
        );
    }
    let mut updated = snap.clone();
    let rows = updated["rows"].as_array_mut().ok_or(STALE)?;
    let mut old = Vec::new();
    rows.retain(|r| {
        if direct_child(field(r, "dn"), dn) {
            old.push(r.clone());
            false
        } else {
            true
        }
    });
    let changes = audit::compare(&json!({"rows":old}), &local);
    rows.extend_from_slice(list(&local, "rows"));
    if rows.len() > MAX_ITEMS {
        return Err("Plafond de 2 000 objets dépassé. Copie conservée.".into());
    }
    let mut ids = BTreeSet::new();
    let mut paths = BTreeSet::new();
    if units.iter().chain(rows.iter()).any(|r| {
        !ids.insert(field(r, "id").to_ascii_lowercase())
            || !paths.insert(field(r, "dn").to_lowercase())
    }) {
        return Err("Chemin ou identité déjà présent dans une autre unité. Relancez le recensement de la branche.".into());
    }
    let mut preview=format!("Actualiser uniquement les enfants directs de {dn} ?\n{} nouveaux · {} absents · {} modifiés · {} alertes. Les autres unités conservent leurs dates. Aucune écriture dans l’annuaire. Seules les trois dernières copies sont conservées.",changes.added,changes.missing,changes.changed,changes.warnings);
    for entry in changes.entries.iter().take(30) {
        let _ = write!(preview, "\n{}\n{}", entry.title(), entry.text);
    }
    if changes.entries.len() > 30 {
        preview.push_str("\nAperçu limité aux 30 premiers écarts. La comparaison complète sera disponible dans Écarts.");
    }
    updated["units"][n] = local["units"][0].take();
    updated["latest"] = json!(now());
    updated["when"] = json!(format!(
        "Mise à jour de {} le {}",
        field(source, "name"),
        date(&updated["latest"])
    ));
    // at reste la date d'origine. Une mise à jour isolée ne rajeunit pas les autres unités.
    Ok(json!({"item":updated,"preview":preview,"ms":timer.elapsed().as_millis() as u64}))
}

const WINDOW: usize = 8;
/// Écarter en mémoire les seules lignes à relire avant la première lecture.
/// Un déplacement entre deux unités du lot ne produit ainsi pas de doublon
/// transitoire. Le document conservé ne change pas avant l’accord final.
fn refresh_batch(snap: &Value, branch: &Branch, read: &mut Read) -> Data {
    let started = std::time::Instant::now();
    let mut work = snap.clone();
    let queue = list(&snap["review"], "pending");
    let units = list(snap, "units");
    let mut selected = Vec::new();
    let mut paths = BTreeSet::new();
    reconcile::next(snap)?;
    let positions = units
        .iter()
        .enumerate()
        .map(|(i, u)| (reconcile::unit_key(u), i))
        .collect::<BTreeMap<_, _>>();
    if positions.len() != units.len() {
        return Err(STALE.into());
    }
    for key in queue.iter().take(WINDOW) {
        let i = *positions.get(key.as_str().ok_or(STALE)?).ok_or(STALE)?;
        if !paths.insert(field(&units[i], "dn").to_lowercase()) {
            return Err(STALE.into());
        }
        selected.push(i);
    }
    work["rows"].as_array_mut().ok_or(STALE)?.retain(|r| {
        !split_dn(field(r, "dn")).is_some_and(|(_, dn)| paths.contains(&dn.to_lowercase()))
    });
    let mut names = String::new();
    for i in &selected {
        if reconcile::next(&work)? != *i {
            return Err(STALE.into());
        }
        let mut next = refresh(&work, *i, branch, read)?;
        reconcile::stage(&mut next)?;
        work = next["item"].take();
        let _ = write!(names, "\n{}", field(&units[*i], "dn"));
    }
    let changes = audit::compare(snap, &work);
    let mut preview=format!("Actualiser ensemble {} unités ?{names}\n{} nouveaux · {} absents · {} modifiés · {} alertes. Après validation, {} unités resteront à relire. Aucune écriture dans l’annuaire. Seules les trois dernières copies sont conservées.",selected.len(),changes.added,changes.missing,changes.changed,changes.warnings,queue.len()-selected.len());
    for entry in changes.entries.iter().take(30) {
        let _ = write!(preview, "\n{}\n{}", entry.title(), entry.text);
    }
    if changes.entries.len() > 30 {
        preview.push_str("\nAperçu limité aux 30 premiers écarts. La comparaison complète sera disponible dans Écarts.");
    }
    work["when"] = json!(format!(
        "Mise à jour de {} unités le {}",
        selected.len(),
        date(&work["latest"])
    ));
    Ok(json!({"item":work,"preview":preview,"ms":started.elapsed().as_millis() as u64}))
}

impl State {
    pub(super) fn sync_unit(
        &mut self,
        doc: &mut Value,
        input: &Value,
        op: &str,
        prior: Pending,
        read: &mut Read,
    ) -> Result<(bool, String, Pending), String> {
        if !doc["census"].is_null() {
            return Err("Terminez d’abord le recensement en cours.".into());
        }
        match op {
            "deskCensusSync" | "deskCensusNext" => {
                let snap = &doc["snapshots"][0];
                let n = if op == "deskCensusNext" {
                    reconcile::next(snap)?
                } else if snap["review"].is_null() {
                    key(input)?
                } else {
                    return Err(
                        "Terminez ou arrêtez la file de relecture avant de relire une autre unité."
                            .into(),
                    );
                };
                let preferred = self.desk.census_scope(doc)?;
                let branch = match &preferred {
                    Some(branch) => branch,
                    None => self.live_branch(self.branch)?,
                };
                let plan = if op == "deskCensusNext" && input["key"] == "batch" {
                    refresh_batch(snap, branch, read)?
                } else {
                    let mut plan = refresh(snap, n, branch, read)?;
                    if op == "deskCensusNext" {
                        reconcile::stage(&mut plan)?;
                    }
                    plan
                };
                Ok((false, String::new(), Some(("deskCensusSyncApply", plan))))
            }
            "deskCensusSyncApply" => {
                let mut plan = consume(prior, op)?;
                // Une seule file au sommet. Rétablir une ancienne version ne
                // doit pas reprendre les lectures déjà terminées.
                doc["snapshots"][0]
                    .as_object_mut()
                    .ok_or(STALE)?
                    .remove("review");
                prepend(doc, "snapshots", plan["item"].take(), 3)?;
                prepend(
                    doc,
                    "measurements",
                    json!({"family":"census","ms":plan["ms"],"at":now(),"ok":true}),
                    500,
                )?;
                self.desk.page = 0;
                self.desk.text.clear();
                self.desk.detail = None;
                Ok((
                    true,
                    "Nouvelle copie enregistrée. Consultez Écarts pour comparer les versions."
                        .into(),
                    None,
                ))
            }
            _ => Err(STALE.into()),
        }
    }
}

fn sync_controls(s: &mut String, doc: &Value, branch: Option<&str>) {
    let snap = &doc["snapshots"][0];
    let units = list(snap, "units");
    if units.is_empty() {
        return;
    }
    s.push_str(r#"<details class="ad-census"><summary>Actualiser une unité de la copie</summary>"#);
    if !branch.is_some_and(|b| b.eq_ignore_ascii_case(field(snap, "base"))) {
        let _=write!(s,"<p>Dans l’explorateur, sélectionnez d’abord la racine du recensement · {}</p></details>",e(field(snap,"base")));
        return;
    }
    s.push_str(r#"<p>Les sous-unités gardent leur dernière lecture. Si la réponse est partielle ou si la branche a changé, la copie reste intacte.</p><div class="ws-scroll"><table><thead><tr><th>Unité</th><th>Lecture</th><th>Objets directs</th><th>Actualisation</th></tr></thead><tbody>"#);
    let ttl = limit(&doc["policy"], "hours", 24).clamp(1, 720) as i64 * 3600;
    let at = now();
    for (i, u) in units.iter().enumerate() {
        let state = if !field(u, "warning").is_empty() {
            " · partielle"
        } else if u["at"]
            .as_i64()
            .is_none_or(|t| t > at || at.saturating_sub(t) >= ttl)
        {
            " · à relire"
        } else {
            ""
        };
        let _ = write!(
            s,
            "<tr{}><td>{}</td><td>{}{state}</td><td>{}</td><td>",
            crate::studio::target(&json!({"on":"ou","dn":u["dn"]})),
            e(field(u, "dn")),
            formats::at(&u["at"]),
            u["count"]
                .as_u64()
                .map(|n| n.to_string())
                .unwrap_or_else(|| "–".into())
        );
        render::button(s, "deskCensusSync", i, "Relire");
        s.push_str("</td></tr>");
    }
    s.push_str("</tbody></table></div></details>");
}

pub(super) fn render(s: &mut String, doc: &Value, branch: Option<&str>) {
    let c = &doc["census"];
    if !c.is_object() {
        reconcile::render(s, doc);
        if doc["snapshots"][0]["review"].is_object() {
            return;
        }
        sync_controls(s, doc, branch);
        s.push_str(r#"<details class="ad-census"><summary>Recenser une unité et ses sous-unités</summary>"#);
        if let Some(b) = branch {
            let _ = write!(
                s,
                r#"<p>Départ · <strong>{}</strong></p><p>Une unité par étape. Reprise dans cet espace, jusqu’à {MAX_UNITS} unités et 2 000 objets visibles.</p><button class="soft" data-op="deskCensusStart">Lire la première unité</button>"#,
                e(b)
            );
        } else {
            s.push_str("<p>Dans l’explorateur, choisissez une unité sous la racine du profil.</p>");
        }
        s.push_str("</details>");
        return;
    }
    let units = list(c, "units");
    let n = c["cursor"].as_u64().unwrap_or_default() as usize;
    let count = list(c, "rows").len();
    let done = c["done"] == true;
    let status = if !done {
        "en cours"
    } else if c["partial"] == true {
        "partiel"
    } else {
        "terminé"
    };
    let _ = write!(
        s,
        r#"<section class="ad-census stack"><h3>Recensement {status} · {} objets</h3><code>{}</code><small>{n} / {} unités traitées · Dernière étape le {}</small>"#,
        count,
        e(field(&c["units"][0], "dn")),
        units.len(),
        formats::at(&c["last"])
    );
    if c["partial"] == true {
        s.push_str(
            r#"<p class="ws-alert">Relevé partiel. Une absence ne prouve aucune suppression.</p>"#,
        );
    }
    if done && n < units.len() {
        let _ = write!(
            s,
            "<p>Plafond de 2 000 objets atteint. {} unités en attente non lues.</p>",
            units.len() - n
        );
    }
    s.push_str("<details><summary>Détail par unité</summary><ul>");
    for (i, u) in units.iter().enumerate() {
        let label = if i >= n {
            "non lue".to_owned()
        } else if let Some(k) = u["count"].as_u64() {
            format!("{k} objets")
        } else {
            "ignorée".to_owned()
        };
        let _ = write!(
            s,
            "<li>{} · {label} {}</li>",
            e(field(u, "dn")),
            e(field(u, "warning"))
        );
    }
    s.push_str("</ul></details><div class=\"actions\">");
    if !done {
        if let Some(next) = units.get(n) {
            let _ = write!(
                s,
                "<small>Prochaine unité · {}</small>",
                e(field(next, "name"))
            );
        }
        if branch.is_some() {
            s.push_str(r#"<button class="soft" data-op="deskCensusResume">Lire la suite</button><button class="outline" data-op="deskCensusSkip">Ignorer cette branche</button>"#);
        } else {
            let _ = write!(s, "<small>{SELECT}</small>");
        }
    } else if count > 0 {
        s.push_str(r#"<button class="soft" data-op="deskCensusSave">Classer en copie hors connexion</button>"#);
    }
    s.push_str(r#"<button class="outline" data-op="deskCensusClear">Abandonner le recensement</button></div></section>"#);
}

#[cfg(test)]
mod tests {
    use super::*;
    const BASE: &str = "OU=Exemple,DC=demo,DC=invalid";

    fn id(n: usize) -> String {
        format!("{n:08x}-3333-4444-8555-666666666666")
    }

    fn branch() -> Branch {
        Branch {
            name: "Exemple".into(),
            dn: BASE.into(),
            guid: id(0),
            live: true,
            ..Branch::default()
        }
    }

    fn child(base: &str, n: usize) -> Value {
        json!({"kind":"ou","name":format!("Zone {n}"),"id":id(n),"dn":format!("OU=Zone {n},{base}")})
    }

    fn object(base: &str, n: usize) -> Value {
        json!({"kind":"user","name":format!("Objet {n}"),"id":id(n),"dn":format!("CN=Objet {n},{base}"),"unused":"NE_PAS_COPIER"})
    }

    fn first(q: &Value) -> Data {
        let base = field(q, "base");
        assert_eq!(q["action"], "DirectoryBrowse");
        let (op, entries) = match (field(q, "op"), base) {
            ("tree", "DC=demo,DC=invalid") => (
                "tree",
                json!([{"id":id(0),"kind":"ou","name":"Exemple","dn":BASE}]),
            ),
            ("tree", BASE) => ("tree", json!([child(BASE, 1)])),
            ("list", BASE) => ("list", json!([object(BASE, 99)])),
            _ => panic!("Lecture imprévue"),
        };
        Ok(json!({"base":base,"op":op,"rows":entries}))
    }

    #[test]
    fn census_requests_pass_the_native_parser_before_cancellation() {
        let root = &crate::enterprise::active().scope;
        let b = Branch {
            dn: format!(r"OU=Exemple\, Est,{root}"),
            ..branch()
        };
        let mut c = open(&b).unwrap();
        let mut directory = crate::directory::Directory::default();
        let mut checked = Vec::new();
        let mut read = |q: &Value| {
            // Le point d’annulation se situe juste après la validation de la
            // portée et la construction de Request, avant toute connexion.
            let parsed = std::sync::atomic::AtomicBool::new(false);
            let stop = || {
                parsed.store(true, std::sync::atomic::Ordering::Relaxed);
                true
            };
            assert!(directory.browse(q, &stop).is_err());
            assert!(parsed.load(std::sync::atomic::Ordering::Relaxed));
            let base = field(q, "base");
            checked.push(field(q, "op").to_owned());
            let rows = if base == root {
                json!([{"id":b.guid,"kind":"ou","name":b.name,"dn":b.dn}])
            } else {
                assert_eq!(base, b.dn);
                if q["op"] == "tree" {
                    json!([])
                } else {
                    assert_eq!(q["kind"], "all");
                    assert_eq!(q["query"], "");
                    assert_eq!(q["recursive"], false);
                    json!([object(base, 9)])
                }
            };
            Ok(json!({"base":base,"op":q["op"],"rows":rows}))
        };
        advance(&mut c, &b, &mut read, false).unwrap();
        assert_eq!(checked, ["tree", "tree", "list"]);
        assert_eq!(c["done"], true);
        assert_eq!(c["partial"], false);
    }

    #[test]
    fn census_recovers_after_interruption_but_rejects_replaced_or_unrelated_units() {
        let b = branch();
        let mut c = open(&b).unwrap();
        advance(&mut c, &b, &mut first, false).unwrap();
        assert_eq!(c["cursor"], 1);
        assert_eq!(c["done"], false);
        assert!(c["rows"][0]["unused"].is_null());
        let checkpoint = c.clone();
        let changed = Branch {
            guid: id(3),
            ..branch()
        };
        assert!(advance(&mut c, &changed, &mut |_| panic!(), false).is_err());
        assert!(advance(
            &mut c,
            &b,
            &mut |_| Err("Lecture interrompue".into()),
            false
        )
        .is_err());
        assert!(advance(
            &mut c,
            &b,
            &mut |q| {
                let mut r = first(q)?;
                r["rows"][0]["id"] = json!(id(4));
                Ok(r)
            },
            false
        )
        .is_err());
        assert!(advance(
            &mut c,
            &b,
            &mut |q| {
                if matches!(field(q, "base"), BASE | "DC=demo,DC=invalid") {
                    return first(q);
                }
                Ok(json!({"op":"tree","base":q["base"],"rows":[child(BASE,2)]}))
            },
            false
        )
        .is_err());
        assert_eq!(c, checkpoint);
        advance(&mut c, &b, &mut |_| panic!(), true).unwrap();
        assert_eq!(c["done"], true);
        assert_eq!(c["partial"], true);
        assert!(advance(&mut c, &b, &mut |_| panic!(), false).is_err());
    }

    #[test]
    fn census_limits_units_and_items_and_reports_incomplete_readings() {
        let b = branch();
        let mut c = open(&b).unwrap();
        let mut read = |q: &Value| {
            if field(q, "base") != BASE {
                return first(q);
            }
            let entries: Vec<_> = if q["op"] == "tree" {
                (1..=MAX_UNITS).map(|i| child(BASE, i)).collect()
            } else {
                (0..=MAX_ITEMS).map(|i| object(BASE, 1000 + i)).collect()
            };
            Ok(json!({"op":q["op"],"base":BASE,"rows":entries}))
        };
        advance(&mut c, &b, &mut read, false).unwrap();
        assert_eq!(list(&c, "units").len(), MAX_UNITS);
        assert_eq!(list(&c, "rows").len(), MAX_ITEMS);
        assert_eq!(c["done"], true);
        assert_eq!(c["partial"], true);
        let mut html = String::new();
        render(&mut html, &json!({"census":c}), Some(&b.name));
        assert!(html.contains("Plafond"));
        assert!(!html.contains("deskCensusResume"));
        assert!(html.contains("hors plafond"));
    }

    #[test]
    fn census_covers_nested_units_and_projects_distinct_objects() {
        let b = branch();
        let mut c = open(&b).unwrap();
        advance(&mut c, &b, &mut first, false).unwrap();
        let mut read = |q: &Value| {
            let base = field(q, "base");
            if base == "DC=demo,DC=invalid" {
                return first(q);
            }
            let entries = if q["op"] == "tree" {
                if base == BASE {
                    json!([child(BASE, 1)])
                } else if base.starts_with("OU=Zone 1,") {
                    json!([child(base, 2)])
                } else {
                    json!([])
                }
            } else {
                assert_eq!(q["recursive"], false);
                if base.starts_with("OU=Zone 1,") {
                    json!([object(base, 99)])
                } else {
                    json!([object(base, 100)])
                }
            };
            Ok(
                json!({"op":q["op"],"base":base,"rows":entries,"partial":base.starts_with("OU=Zone 2,")}),
            )
        };
        advance(&mut c, &b, &mut read, false).unwrap();
        assert_eq!(c["done"], false);
        assert_eq!(list(&c, "units").len(), 3);
        assert!(field(&c["units"][1], "warning").contains("répétés"));
        advance(&mut c, &b, &mut read, false).unwrap();
        assert_eq!(c["done"], true);
        assert_eq!(c["partial"], true);
        assert_eq!(list(&c, "rows").len(), 2);
        assert!(field(&c["units"][2], "warning").contains("partielle"));
    }

    #[test]
    fn refresh_updates_direct_children_only_and_never_ages_other_units() {
        let b = branch();
        let other = child(BASE, 1);
        let nested = project(&object(field(&other, "dn"), 101));
        let snap = json!({"at":42,"partial":false,"base":BASE,
            "units":[unit(BASE,&b.guid,&b.name),other],
            "rows":[project(&object(BASE,100)),nested]});
        let plan = refresh(&snap, 0, &b, &mut first).unwrap();
        let updated = &plan["item"];
        assert_eq!(updated["at"], 42);
        assert!(updated["latest"].as_i64().is_some());
        assert_eq!(updated["units"][1], other);
        assert_eq!(updated["units"][0]["count"], 1);
        assert_eq!(updated["rows"], json!([nested, project(&object(BASE, 99))]));
        assert!(field(&plan, "preview").contains("1 nouveaux · 1 absents"));
        assert!(!plan.to_string().contains("NE_PAS_COPIER"));
        assert!(refresh(&snap, 0, &b, &mut |q| {
            let mut answer = first(q)?;
            if q["op"] == "list" {
                answer["partial"] = json!(true);
            }
            Ok(answer)
        })
        .is_err());
        assert!(refresh(&snap, 0, &b, &mut |q| {
            let mut answer = first(q)?;
            if q["base"] == BASE && q["op"] == "tree" {
                answer["rows"] = json!([]);
            }
            Ok(answer)
        })
        .is_err());
        let mut moved = snap.clone();
        moved["rows"][1]["id"] = json!(id(99));
        assert!(refresh(&moved, 0, &b, &mut first).is_err());
        let mut wrong = b;
        wrong.guid = id(7);
        assert!(refresh(&snap, 0, &wrong, &mut |_| panic!(
            "Aucune lecture pour une autre unité"
        ))
        .is_err());
        assert_eq!(snap["rows"][0]["id"], id(100));
    }

    #[test]
    fn census_interface_resumes_across_windows_and_requires_local_confirmation() {
        for op in [
            "deskCensusStart",
            "deskCensusSync",
            "deskCensusSyncApply",
            "deskCensusResume",
            "deskCensusSkip",
            "deskCensusSave",
            "deskCensusSaveApply",
            "deskCensusClear",
            "deskCensusClearApply",
        ] {
            for k in ["adIndex", "adDesk", "adCensus"] {
                assert!(blocked(op, |f| f == k));
            }
        }
        let mut data = json!({"revision":0,"data":{}});
        let mut read = |q: &Value| {
            if q["action"] == "DirectoryDesk" {
                if q["op"] == "save" {
                    assert_eq!(q["expected"], data["revision"]);
                    data =
                        json!({"revision":data["revision"].as_u64().unwrap()+1,"data":q["data"]});
                } else {
                    assert_eq!(q["op"], "load");
                }
                return Ok(data.clone());
            }
            first(q)
        };
        let mut run = |s: &mut State, op: &str| {
            s.run(
                &json!({"op":op,"key":"0","base":"OU=Interdit,DC=demo,DC=invalid"}),
                &[],
                &[],
                &mut read,
            )
        };
        let mut s = State::default();
        run(&mut s, "deskIndex").unwrap();
        assert!(run(&mut s, "deskCensusStart").is_err());
        s.branches.push(branch());
        s.branch = 1;
        let result = run(&mut s, "deskIndex").unwrap();
        assert!(field(&result, "html").contains("deskCensusStart"));
        let result = run(&mut s, "deskCensusStart").unwrap();
        assert!(field(&result, "html").contains("deskCensusResume"));
        let mut other = State::default();
        let page = run(&mut other, "deskIndex").unwrap();
        let html = field(&page, "html");
        assert!(html.contains("deskCensusClear") && !html.contains("deskCensusResume"));
        assert!(run(&mut other, "deskCensusResume").is_err());
        other.branches.push(branch());
        other.branch = 1;
        run(&mut other, "deskCensusSkip").unwrap();
        assert!(run(&mut s, "deskCensusResume").is_err());
        assert!(run(&mut other, "deskCensusSaveApply").is_err());
        run(&mut other, "deskCensusSave").unwrap();
        run(&mut other, "deskCancel").unwrap();
        assert!(run(&mut other, "deskCensusSaveApply").is_err());
        run(&mut other, "deskCensusSave").unwrap();
        let result = run(&mut other, "deskCensusSaveApply").unwrap();
        let html = field(&result, "html");
        assert!(html.contains("Objet 99") && html.contains("Lecture partielle"));
        assert!(other.desk.doc["census"].is_null());
        run(&mut other, "deskCensusStart").unwrap();
        assert!(run(&mut other, "deskCensusClearApply").is_err());
        let page = run(&mut other, "deskCensusClear").unwrap();
        let html = field(&page, "html");
        assert!(html.contains("deskCensusClearApply") && html.contains("deskCancel"));
        run(&mut other, "deskCensusClearApply").unwrap();
        assert!(other.desk.doc["census"].is_null());
        assert_eq!(list(&other.desk.doc, "snapshots").len(), 1);
        let saved = other.desk.doc.clone();
        assert!(run(&mut other, "deskCensusSyncApply").is_err());
        let page = run(&mut other, "deskIndex").unwrap();
        let objects = crate::studio::targets(field(&page, "html"));
        for u in list(&saved["snapshots"][0], "units") {
            assert!(objects.contains(&json!({"on":"ou","dn":u["dn"]})));
        }
        let page = run(&mut other, "deskCensusSync").unwrap();
        assert!(field(&page, "html").contains("deskCensusSyncApply"));
        assert_eq!(other.desk.doc, saved);
        run(&mut other, "deskCancel").unwrap();
        assert!(run(&mut other, "deskCensusSyncApply").is_err());
        run(&mut other, "deskCensusSync").unwrap();
        run(&mut other, "deskCensusSyncApply").unwrap();
        assert_eq!(other.desk.doc["snapshots"][1], saved["snapshots"][0]);
        assert_eq!(other.desk.doc["snapshots"][0]["partial"], true);
        assert_eq!(other.desk.doc["measurements"][0]["family"], "census");
    }

    #[test]
    fn grouped_refresh_can_follow_a_move_but_never_accepts_half_a_reading() {
        let b = branch();
        let sub = child(BASE, 1);
        let mut saved = object(field(&sub, "dn"), 99);
        saved["name"] = json!("Avant");
        let mut snap = json!({"base":BASE,"at":42,"partial":false,
          "units":[unit(BASE,&b.guid,&b.name),sub],"rows":[project(&saved)]});
        let keys = list(&snap, "units")
            .iter()
            .map(reconcile::unit_key)
            .collect::<Vec<_>>();
        snap["review"] = json!({"version":1,"scope":keys[0],"pending":keys,"total":2});
        let original = snap.clone();
        let mut html = String::new();
        reconcile::render(&mut html, &json!({"snapshots":[snap]}));
        assert!(html.contains("Relire 2 unités ensemble"));
        let attempt = |fail: bool| {
            refresh_batch(&snap, &b, &mut |q| {
                if q["base"] == sub["dn"] {
                    return Ok(json!({"base":q["base"],"op":q["op"],"rows":[],"partial":fail}));
                }
                first(q)
            })
        };
        assert!(attempt(true).is_err());
        assert_eq!(original, snap);
        let plan = attempt(false).unwrap();
        assert_eq!(original, snap);
        assert!(plan["item"]["review"].is_null());
        assert_eq!(plan["item"]["partial"], false);
        assert_eq!(plan["item"]["rows"][0]["id"], id(99));
        assert_eq!(plan["item"]["units"][0]["count"], 1);
        assert_eq!(plan["item"]["units"][1]["count"], 0);
        snap["review"]["pending"][1] = json!(keys[0]);
        assert!(refresh_batch(&snap, &b, &mut |_| panic!()).is_err());
    }
    #[test]
    fn review_reopens_at_the_same_unit_after_incomplete_read_or_cancel() {
        let b = branch();
        let child = child(BASE, 1);
        let mut store = json!({"revision":5,"data":{"snapshots":[{
            "base":BASE,"at":42,"partial":true,
            "units":[unit(BASE,&b.guid,&b.name),child],
            "rows":[project(&object(BASE,100))]
        }]}});
        let fail = std::cell::Cell::new(true);
        let mut run = |s: &mut State, op: &str| {
            s.run(&json!({"op":op,"key":"all"}),&[],&[],&mut |q|{
            if q["action"]=="DirectoryDesk" {
                if q["op"]=="save" {
                    assert_eq!(q["expected"],store["revision"]);
                    store=json!({"revision":store["revision"].as_u64().unwrap()+1,"data":q["data"]});
                }
                return Ok(store.clone());
            }
            if q["base"]==child["dn"]{
                return Ok(json!({"base":q["base"],"op":q["op"],"rows":[],"partial":fail.get()}));
            }
            first(q)
        })
        };
        let mut a = State::default();
        run(&mut a, "deskIndex").unwrap();
        a.branches.push(branch());
        a.branch = 1;
        assert!(run(&mut a, "deskCensusPlanApply").is_err());
        run(&mut a, "deskCensusPlan").unwrap();
        run(&mut a, "deskCensusPlanApply").unwrap();
        assert_eq!(reconcile::next(&a.desk.doc["snapshots"][0]).unwrap(), 0);
        run(&mut a, "deskCensusNext").unwrap();
        run(&mut a, "deskCancel").unwrap();
        assert!(run(&mut a, "deskCensusSyncApply").is_err());
        run(&mut a, "deskCensusNext").unwrap();
        run(&mut a, "deskCensusSyncApply").unwrap();
        assert!(a.desk.doc["snapshots"][1]["review"].is_null());
        let mut second = State::default();
        let page = run(&mut second, "deskIndex").unwrap();
        assert!(field(&page, "html").contains("deskCensusNext"));
        second.branches.push(branch());
        second.branch = 1;
        let checkpoint = second.desk.doc.clone();
        assert_eq!(reconcile::next(&checkpoint["snapshots"][0]).unwrap(), 1);
        assert!(run(&mut second, "deskCensusNext").is_err());
        assert_eq!(checkpoint, second.desk.doc);
        fail.set(false);
        run(&mut second, "deskCensusNext").unwrap();
        run(&mut second, "deskCensusSyncApply").unwrap();
        assert!(second.desk.doc["snapshots"][0]["review"].is_null());
        assert_eq!(second.desk.doc["snapshots"][0]["partial"], false);
        assert_eq!(second.desk.doc["snapshots"][0]["rows"][0]["id"], id(99));
        assert!(run(&mut a, "deskCensusNext").is_err());
    }
}
