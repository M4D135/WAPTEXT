//! Brouillons éphémères. La page ne fournit jamais d’identité ni d’index de
//! ligne à la confirmation. Chaque changement repasse par la commande unitaire.
use super::*;

const LIMIT: usize = 25;

#[derive(Default)]
pub(in crate::domenia) struct LinkBatch {
    items: Vec<Change>,
    open: bool,
}

struct Change {
    request: Value,
    origin: &'static str,
    step: Step,
    when: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Draft,
    Ready,
    Skipped,
    Verified,
    Refused,
    Uncertain,
}

impl Step {
    fn label(self) -> &'static str {
        match self {
            Self::Draft => "À relire",
            Self::Ready => "À confirmer",
            Self::Skipped => "Ignoré",
            Self::Verified => "Vérifié",
            Self::Refused => "Refusé",
            Self::Uncertain => "À contrôler",
        }
    }
}

impl Change {
    fn verb(&self) -> &'static str {
        if self.request["operation"] == "groupAdd" {
            "Ajouter"
        } else {
            "Retirer"
        }
    }

    fn set(&mut self, step: Step) {
        self.step = step;
        self.when = stamp();
    }

    fn review(&self, query: &mut Read) -> Result<(), String> {
        let request = &self.request;
        crate::directory::membership::question(request)?;
        for role in ["object", "group"] {
            let item = &request[role];
            let detail = query(
                &json!({"action":"DirectoryBrowse","op":"detail","kind":item["kind"],"dn":item["dn"],"id":item["id"]}),
            )?;
            let (rows, _) = rows(detail, "detail", "")?;
            if rows.len() != 1
                || ["kind", "id", "dn", "account", "name"]
                    .iter()
                    .any(|k| rows[0][*k] != item[*k])
            {
                return Err(
                    "Identité modifiée ou indisponible. Passez ce lien et relisez les fiches."
                        .into(),
                );
            }
            // Seule une demande qui annonce un compte désactivé admet cet état.
            let disabled = request["disabled"] == true;
            if role == "object" && rows[0]["enabled"] != !disabled {
                return Err(if disabled {
                    "Le compte n’est plus désactivé ou son état est inconnu. Aucune modification."
                } else {
                    "Compte inactif ou état inconnu. Aucune modification."
                }
                .into());
            }
            // L’annuaire refuserait à l’envoi : le dire avant la confirmation.
            if role == "group" && rows[0]["groups"].as_array().is_some_and(|g| !g.is_empty()) {
                return Err("Ce groupe appartient lui-même à un autre groupe. La console ne le modifie pas. Passez ce lien et demandez ce changement à un administrateur.".into());
            }
            if role == "group" && rows[0]["fieldRights"]["member"] != true {
                return Err(crate::directory::membership::DENIED.into());
            }
        }
        let direct = management::direct_membership(query, &request["object"], &request["group"])?;
        if direct == (request["operation"] == "groupAdd") {
            return Err(
                "Le lien a changé depuis sa préparation. Aucune modification. Passez ce lien."
                    .into(),
            );
        }
        Ok(())
    }
}

impl LinkBatch {
    fn current(&self) -> Option<usize> {
        self.items
            .iter()
            .position(|v| matches!(v.step, Step::Draft | Step::Ready))
    }

    fn halted(&self) -> bool {
        self.items.iter().any(|v| v.step == Step::Uncertain)
    }

    /// Le lien relu redevient un brouillon. Les autres gardent leur résultat.
    pub(in crate::domenia) fn ready(&self) -> bool {
        self.items.iter().any(|v| v.step == Step::Ready)
    }
    pub(in crate::domenia) fn unready(&mut self) -> bool {
        let mut changed = false;
        for item in self.items.iter_mut().filter(|v| v.step == Step::Ready) {
            item.set(Step::Draft);
            changed = true;
        }
        changed
    }

    /// Série inachevée, ou suivi d’un autre compte qui n’a pas encore été fermé.
    pub(in crate::domenia) fn busy(&self, object: &str) -> bool {
        self.halted()
            || self.current().is_some()
            || self.items.iter().any(|c| !field(&c.request["object"], "id").eq_ignore_ascii_case(object))
    }
    #[cfg(test)]
    pub(in crate::domenia) fn skip_all(&mut self) {
        self.items.iter_mut().for_each(|c| c.set(Step::Skipped));
    }
    pub(in crate::domenia) fn full(&self) -> bool {
        self.items.len() >= LIMIT
    }
    /// Ouvre la série préparée. Faux si elle est vide.
    pub(in crate::domenia) fn start(&mut self) -> bool {
        self.open = !self.items.is_empty();
        self.open
    }
    /// Lien de la série, puis son résultat s’il en a un.
    pub(in crate::domenia) fn settled(&self, op: &str, object: &str, group: &str) -> Option<Option<(&'static str, String)>> {
        let same = |v: &Value, id: &str| field(v, "id").eq_ignore_ascii_case(id);
        let item = self.items.iter().find(|c| c.request["operation"] == op && same(&c.request["object"], object) && same(&c.request["group"], group))?;
        Some((!matches!(item.step, Step::Draft | Step::Ready)).then(|| (item.step.label(), item.when.clone())))
    }

    pub(in crate::domenia) fn push(&mut self, request: Value) -> Result<(), String> {
        self.push_from(request, "")
    }

    pub(in crate::domenia) fn push_from(&mut self, request: Value, origin: &'static str) -> Result<(), String> {
        if self.items.len() >= LIMIT {
            return Err(format!(
                "Limite de {LIMIT} changements atteinte. Terminez cette série."
            ));
        }
        if self.items.iter().any(|other| {
            ["object", "group"].iter().all(|role| {
                field(&other.request[*role], "id")
                    .eq_ignore_ascii_case(field(&request[*role], "id"))
            })
        }) {
            return Err("Ce lien figure déjà dans la série.".into());
        }
        self.items.push(Change {
            request,
            origin,
            step: Step::Draft,
            when: stamp(),
        });
        Ok(())
    }

    fn export(&self) -> String {
        let mut out = String::from("Date locale\tCompte\tGroupe\tAction\tÉtat\r\n");
        for item in &self.items {
            let _ = write!(
                out,
                "{}\t{}\t{}\t{}\t{}\r\n",
                item.when,
                cell(field(&item.request["object"], "account")),
                cell(field(&item.request["group"], "account")),
                item.verb(),
                item.step.label()
            );
        }
        out
    }
}

impl State {
    pub(crate) fn link_feature(&self, op: &str) -> Option<&str> {
        let req = if op == "adLinkQueue" {
            self.membership.as_ref()?
        } else {
            &self
                .link_batch
                .items
                .get(self.link_batch.current()?)?
                .request
        };
        req["operation"].as_str()
    }
    pub(crate) fn link_origin(&self) -> &'static str {
        let plan = &self.link_batch;
        if !plan.open {
            return "";
        }
        plan.current().map_or("", |i| plan.items[i].origin)
    }
    pub(crate) fn reviewing_links(&self) -> bool {
        self.link_batch.open
    }

    pub(in crate::domenia) fn link_request(&self, op: &str) -> Data {
        let plan = &self.link_batch;
        let item = &plan.items[plan.current().ok_or(REREAD)?];
        if !plan.open
            || plan.halted()
            || item.step != Step::Ready
            || item.request["operation"] != op
        {
            return Err(REREAD.into());
        }
        crate::directory::membership::question(&item.request)?;
        Ok(item.request.clone())
    }

    pub(in crate::domenia) fn links_action(&mut self, input: &Value, query: &mut Read) -> Data {
        if input.as_object().map(|o| o.len()) != Some(1) {
            return Err(STALE.into());
        }
        let op = field(input, "op");
        if !self.reviewing_links() {
            match op {
                "adLinkQueue" => {
                    let draft = self.membership.as_ref().ok_or(REREAD)?;
                    let request = self.management_request(field(draft, "operation"))?;
                    self.link_batch.push(request)?;
                    self.membership = None;
                }
                "adLinkBoard" if !self.link_batch.items.is_empty() => {
                    self.close();
                    self.link_batch.open = true;
                }
                _ => return Err(STALE.into()),
            }
            return Ok(json!({}));
        }
        match op {
            "adLinkClose" => self.link_batch = LinkBatch::default(),
            "adLinkExport" => return Ok(json!({"export":self.link_batch.export()})),
            "adLinkNext" if !self.link_batch.halted() => {
                if let Some(i) = self.link_batch.current() {
                    self.link_batch.items[i].set(Step::Draft);
                }
                self.link_batch.open = false;
            }
            _ => {
                let plan = &self.link_batch;
                let i = plan.current().filter(|_| !plan.halted()).ok_or(STALE)?;
                match op {
                    "adLinkSkip" => self.link_batch.items[i].set(Step::Skipped),
                    "adLinkReview" if plan.items[i].step == Step::Draft => {
                        plan.items[i].review(query)?;
                        self.link_batch.items[i].set(Step::Ready);
                    }
                    "groupAdd" | "groupRemove" => {
                        let request = self.recovery_request(input)?;
                        let receipt = intervention_receipt(query(&request));
                        let step = if receipt["cancelled"] == true {
                            Step::Draft
                        } else if receipt["refused"] == true {
                            Step::Refused
                        } else if receipt["verified"] == true
                            && !field(&receipt, "message").is_empty()
                        {
                            // Le reçu natif contient la vérification sur le contrôleur d’écriture.
                            Step::Verified
                        } else {
                            Step::Uncertain
                        };
                        self.link_batch.items[i].set(step);
                        if let Ok(list) = self.current_mut() {
                            list.past = true;
                        }
                        return Ok(
                            json!({"message":field(&receipt,"message"),"verified":step==Step::Verified,
                            "failed":step==Step::Refused,"cancelled":step==Step::Draft}),
                        );
                    }
                    _ => return Err("Terminez la série ou revenez à la recherche.".into()),
                }
            }
        }
        Ok(json!({}))
    }

    pub(in crate::domenia) fn links_button(&self, out: &mut String) {
        let n = self.link_batch.items.len();
        if n > 0 {
            let _ = write!(
                out,
                r#"<button class="outline" data-op="adLinkBoard">Changements de groupes · {n}</button>"#
            );
        }
    }

    pub(in crate::domenia) fn queue_link_button(&self, out: &mut String) {
        if self.membership.is_some() && self.recovery_object().is_some() {
            let feature = if self.link_feature("adLinkQueue") == Some("groupAdd") {
                "groupAdd"
            } else {
                "groupRemove"
            };
            let _ = write!(
                out,
                r#"<button type="button" class="outline ad-link-batch ad-{feature}" data-op="adLinkQueue">Préparer ce lien avec d’autres changements</button>"#
            );
        }
    }

    pub(in crate::domenia) fn link_panel(&self, response: &Value) -> Option<String> {
        let plan = &self.link_batch;
        if !plan.open {
            return None;
        }
        let mut out = String::from(
            r#"<div class="stack"><h3>Changements de groupes</h3><p>Une relecture et une confirmation distincte par lien. Les changements vérifiés sont déjà appliqués. La fermeture efface le suivi local et les brouillons.</p>"#,
        );
        if !field(response, "message").is_empty() {
            let class = if response["verified"] == true {
                "note"
            } else {
                "ws-alert"
            };
            let _ = write!(
                out,
                r#"<p class="{class}" role="status">{}</p>"#,
                e(field(response, "message"))
            );
        }
        let current = plan.current();
        out.push_str(r#"<div class="ws-scroll"><table><thead><tr><th>Compte</th><th>Groupe</th><th>Action</th><th>État</th><th>Heure</th></tr></thead><tbody>"#);
        for (i, item) in plan.items.iter().enumerate() {
            let marker = if current == Some(i) && !plan.halted() {
                r#" aria-current="step""#
            } else {
                ""
            };
            let _ = write!(
                out,
                r#"<tr{marker}><th scope="row">{}</th><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>"#,
                e(field(&item.request["object"], "account")),
                e(field(&item.request["group"], "account")),
                item.verb(),
                item.step.label(),
                crate::formats::text(&item.when)
            );
        }
        out.push_str("</tbody></table></div>");
        if plan.halted() {
            out.push_str(r#"<p class="ws-alert">Série interrompue. Vérifiez le lien dans l’annuaire et consultez les reçus avant toute autre intervention. Ne relancez pas la commande.</p>"#);
        } else if let Some(i) = current {
            let item = &plan.items[i];
            let _ = write!(
                out,
                "<h4>Lien {} sur {} · {}</h4>",
                i + 1,
                plan.items.len(),
                item.verb()
            );
            for role in ["object", "group"] {
                let entry = &item.request[role];
                let _ = write!(
                    out,
                    "<div><strong>{}</strong> · {}</div>",
                    e(field(entry, "name")),
                    e(field(entry, "dn"))
                );
            }
            out.push_str(r#"<div class="actions">"#);
            let origin = if item.origin.is_empty() { String::new() } else { format!(" ad-from-{}", item.origin) };
            if item.step == Step::Ready {
                let _ = write!(
                    out,
                    r#"<button class="gradient ad-link-batch{origin}" data-op="{}">{} et confirmer dans Windows…</button>"#,
                    e(field(&item.request, "operation")),
                    item.verb()
                );
            } else {
                let _ = write!(
                    out,
                    r#"<button class="gradient ad-{}{origin}" data-op="adLinkReview">Relire le compte, le groupe et le lien</button>"#,
                    e(field(&item.request, "operation"))
                );
            }
            out.push_str(
                r#"<button class="outline" data-op="adLinkSkip">Passer ce lien</button></div>"#,
            );
        } else {
            out.push_str("<p>Fin de la série.</p>");
        }
        out.push_str(r#"<div class="actions">"#);
        if !plan.halted() && plan.items.len() < LIMIT {
            out.push_str(
                r#"<button class="outline" data-op="adLinkNext">Préparer d’autres liens</button>"#,
            );
        }
        out.push_str(r#"<button class="outline" data-op="adLinkExport">Exporter le suivi</button><button class="link" data-op="adLinkClose">Fermer et effacer la série</button></div></div>"#);
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn local(s: &mut State, op: &str) -> Data {
        s.run(&json!({"op":op}), &[], &[], &mut |_| {
            panic!("lecture inattendue")
        })
    }
    fn stage(s: &mut State, add: bool) {
        let scope = &crate::enterprise::active().scope;
        let row = json!({"kind":"user","id":"bbbbbbbb-1111-4333-8444-aaaaaaaaaaaa",
            "dn":format!("CN=Exemple,{scope}"),"name":"Exemple","account":"exemple","enabled":true});
        let id = if add {
            "aaaaaaaa-1111-4333-8444-aaaaaaaaaaaa"
        } else {
            "eeeeeeee-1111-4333-8444-aaaaaaaaaaaa"
        };
        let label = if add { "Lecture" } else { "Visite" };
        let group = json!({"kind":"group","id":id,"dn":format!("CN={label},{scope}"),"name":label,"account":label});
        for form in [
            json!({"op":"list","kind":"user"}),
            json!({"op":"peek","key":"0"}),
            json!({"op":"detail"}),
        ] {
            s.run(&form, &[], &[], &mut |q| {
                Ok(json!({"op":q["op"],"rows":[row]}))
            })
            .unwrap();
        }
        let result = s
            .run(
                &json!({"op":"groupLookup","lookup":label}),
                &[],
                &[],
                &mut |q| match field(q, "action") {
                    "DirectoryMembershipCheck" => Ok(json!({"member":!add})),
                    "DirectoryBrowse" => Ok(json!({"op":q["op"],"rows":[group]})),
                    _ => panic!(),
                },
            )
            .unwrap();
        assert!(field(&result, "html").contains("adLinkQueue"));
    }
    fn review(s: &mut State, present: bool, allowed: bool) -> Data {
        let req = s.link_batch.items[s.link_batch.current().unwrap()]
            .request
            .clone();
        s.run(
            &json!({"op":"adLinkReview"}),
            &[],
            &[],
            &mut |q| match field(q, "action") {
                "DirectoryMembershipCheck" => Ok(json!({"member":present})),
                "DirectoryBrowse" => {
                    let mut row = req[if q["kind"] == "group" {
                        "group"
                    } else {
                        "object"
                    }]
                    .clone();
                    row["enabled"] = json!(true);
                    row["fieldRights"] = json!({"member":allowed});
                    assert_eq!(row["id"], q["id"]);
                    Ok(json!({"op":"detail","rows":[row]}))
                }
                _ => panic!(),
            },
        )
    }

    #[test]
    fn each_link_requires_its_own_review_and_confirmation() {
        let mut s = State::default();
        for add in [true, true, false] {
            stage(&mut s, add);
            let duplicate = add && !s.link_batch.items.is_empty();
            assert_eq!(local(&mut s, "adLinkQueue").is_err(), duplicate);
        }
        assert_eq!(s.link_batch.items.len(), 2);
        local(&mut s, "adLinkBoard").unwrap();
        assert!(local(&mut s, "groupAdd").is_err());
        assert!(review(&mut s, true, true).is_err());
        assert!(review(&mut s, false, false).is_err());
        assert!(local(&mut s, "groupAdd").is_err());
        review(&mut s, false, true).unwrap();
        assert!(s
            .recovery_request(&json!({"op":"groupAdd","key":"0"}))
            .is_err());
        assert!(local(&mut s, "groupRemove").is_err());
        local(&mut s, "adLinkNext").unwrap();
        local(&mut s, "adLinkBoard").unwrap();
        assert!(local(&mut s, "groupAdd").is_err());
        for (i, op) in ["groupAdd", "groupRemove"].iter().enumerate() {
            review(&mut s, i == 1, true).unwrap();
            let req = s.recovery_request(&json!({"op":op})).unwrap();
            let mut writes = 0;
            let response = s
                .run(&json!({"op":op}), &[], &[], &mut |q| {
                    assert_eq!(*q, req);
                    assert_eq!(q["action"], "DirectoryMembership");
                    writes += 1;
                    Ok(json!({"verified":true,"message":"Lien vérifié"}))
                })
                .unwrap();
            assert_eq!(response["verified"], true);
            assert_eq!(writes, 1);
            assert!(local(&mut s, op).is_err());
        }
        let result = local(&mut s, "adLinkExport").unwrap();
        assert_eq!(field(&result, "export").matches("Vérifié").count(), 2);
        assert!(!field(&result, "export").contains("CN="));
        local(&mut s, "adLinkClose").unwrap();
        assert!(local(&mut s, "adLinkBoard").is_err());
    }

    #[test]
    fn uncertain_result_halts_the_series_and_never_replays() {
        let mut s = State::default();
        for add in [true, false] {
            stage(&mut s, add);
            local(&mut s, "adLinkQueue").unwrap();
        }
        local(&mut s, "adLinkBoard").unwrap();
        review(&mut s, false, true).unwrap();
        let reply = s
            .run(&json!({"op":"groupAdd"}), &[], &[], &mut |_| {
                Err("Interruption".into())
            })
            .unwrap();
        assert_eq!(reply["verified"], false);
        assert!(field(&reply, "html").contains("Série interrompue"));
        for op in ["groupAdd", "adLinkReview", "groupRemove", "adLinkNext"] {
            assert!(local(&mut s, op).is_err());
        }
        local(&mut s, "clear").unwrap();
        assert!(s.link_batch.items.is_empty());
    }
}
