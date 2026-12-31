//! Campagne gardée pour plus tard, décisions et reprises d’une étape. Le fichier chiffré
//! porte le panier, les réglages, les identités et l’avancement. Il ne contient ni jeton ni
//! demande prête : à la reprise, tout se relit, se simule et se confirme de nouveau.
use super::Session;
use crate::coffre::{Coffre, Usage, UNREADABLE};
use crate::{deploy, string};
use serde_json::{json, Value};
use std::collections::HashMap;

type Res<T> = Result<T, String>;
const NONE: &str = "Aucune campagne gardée pour ce compte.";

fn owner(server: &str, user: &str) -> String {
    format!("{server}\n{user}")
}
/// Un contenu incomplet est illisible, jamais une campagne plus petite.
pub(super) fn relire(server: &str, user: &str) -> Res<Value> {
    let kept = Coffre::profile()?.read(Usage::Campagnes, &owner(server, user))?.ok_or(NONE)?;
    let mut v = kept.value;
    let names = v["packages"].as_array().is_some_and(|a| {
        deploy::basket(&a.iter().map(string).collect::<Vec<_>>()).is_ok()
    });
    let hosts = v["hosts"].as_array().is_some_and(|a| {
        !a.is_empty() && a.iter().all(|h| (0..3).all(|i| h[i].is_string()))
    });
    if v["v"] != 1 || !names || !hosts || !v["settings"].is_object() {
        return Err(UNREADABLE.into());
    }
    v["at"] = json!(kept.written.map(|t| crate::ops::stamp(t.into())));
    Ok(v)
}
/// Bandeau de reprise : des nombres et des paquets, aucun poste.
fn resume(v: &Value) -> Value {
    json!({"at":v["at"],"packages":v["packages"],"hosts":v["hosts"].as_array().map(Vec::len),"title":v["title"],
        "wave":v["wave"],"waves":v["waves"],"package":v["package"],"verified":v["verified"],"requests":v["requests"]})
}
/// Tâche d’installation de ce paquet encore attendue ou en cours chez l’agent. Une tâche
/// finie peut dater d’avant l’envoi : l’état du paquet seul en parle.
pub(super) fn attendue(file: &Value, package: &str) -> bool {
    let pending = file["pending"].as_array().into_iter().flatten();
    std::iter::once(&file["running"]).chain(pending).any(|t| {
        t["kind"] == "Installation" && string(&t["package"]).eq_ignore_ascii_case(package)
    })
}
/// Les mêmes postes dans le relevé actuel, et ceux qui sortent du lot avec leur raison.
fn retrouver(kept: &Value, hosts: &[Value]) -> (Vec<usize>, Vec<Value>) {
    let mut by_id: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, h) in hosts.iter().enumerate() {
        by_id.entry(string(&h["uuid"]).to_lowercase()).or_default().push(i);
    }
    let (mut indices, mut out) = (vec![], vec![]);
    for h in kept["hosts"].as_array().into_iter().flatten() {
        let [uuid, name, fqdn] = [0, 1, 2].map(|i| string(&h[i]));
        let reason = match by_id.get(&uuid.to_lowercase()).map(Vec::as_slice) {
            None => "Absent du relevé",
            Some([i]) => match deploy::identity(&hosts[*i]) {
                Err(_) => "Identité à vérifier",
                Ok((_, n, f)) if !n.eq_ignore_ascii_case(name) || !f.eq_ignore_ascii_case(fqdn.trim_end_matches('.')) => {
                    "Renommé"
                }
                Ok(_) => {
                    indices.push(*i);
                    continue;
                }
            },
            Some(_) => "Identité partagée par plusieurs fiches",
        };
        out.push(json!({"name":name,"reason":reason}));
    }
    (indices, out)
}

impl Session {
    /// `null` : rien à reprendre. Un fichier illisible se dit, il ne passe pas pour vide.
    pub(super) fn campagne_gardee(&self) -> Value {
        if self.campagne_off {
            return Value::Null;
        }
        match relire(&self.server, &self.user) {
            Ok(v) => resume(&v),
            Err(e) if e == NONE => Value::Null,
            Err(e) => json!({"issue":e}),
        }
    }
    fn garder(&self) -> Res<()> {
        let c = self.campaign.as_ref().ok_or("Refaites la simulation de campagne.")?;
        let coffre = Coffre::profile()?;
        let owner = owner(&self.server, &self.user);
        // Terminée, elle n’a plus rien à reprendre.
        if c.complete() {
            return coffre.erase(Usage::Campagnes, &owner);
        }
        coffre.write(Usage::Campagnes, &owner, &c.keep(&self.hosts)).map(drop)
    }
    /// Réécrire l’avancement d’une campagne gardée. Un refus du disque se dit à part : ce
    /// qui est parti est parti, et les reçus le protègent déjà.
    pub(super) fn suivre_campagne(&mut self, mut view: Value) -> Value {
        if self.campaign.as_ref().is_some_and(|c| c.kept) && !self.campagne_off {
            if let Err(e) = self.garder() {
                view["keptIssue"] = json!(e);
            }
            view["keptCampaign"] = self.campagne_gardee();
        }
        view
    }
    /// Gestes sur la campagne qui n’envoient rien et n’interrogent pas le serveur.
    pub(super) fn conduire(&mut self, v: &Value) -> Res<Value> {
        let op = string(&v["op"]);
        self.pending = None;
        if op == "CampaignForget" {
            Coffre::profile()?.erase(Usage::Campagnes, &owner(&self.server, &self.user))?;
            if let Some(c) = self.campaign.as_mut() {
                c.kept = false;
            }
            return Ok(json!({"keptCampaign":null}));
        }
        if op == "CampaignRestore" {
            let kept = relire(&self.server, &self.user)?;
            if v["revision"].as_u64() != Some(self.revision) {
                return Err("L’inventaire a changé. Reprenez la campagne sur le nouveau relevé.".into());
            }
            let (indices, out) = retrouver(&kept, &self.hosts);
            if indices.is_empty() {
                return Err("Aucun poste de cette campagne n’est retrouvé avec la même identité.".into());
            }
            self.campaign = None;
            return Ok(json!({"revision":self.revision,"indices":indices,"out":out,
                "packages":kept["packages"],"settings":kept["settings"]}));
        }
        let c = self.campaign.as_mut().ok_or("Refaites la simulation de campagne.")?;
        if op == "CampaignKeep" {
            // Une campagne terminée n’a plus d’étape à contrôler, et rien à garder.
            c.check(v, self.revision)?;
            c.kept = true;
            if let Err(e) = self.garder() {
                if let Some(c) = self.campaign.as_mut() {
                    c.kept = false;
                }
                return Err(e);
            }
            return Ok(json!({"keptCampaign":self.campagne_gardee()}));
        }
        c.check(v, self.revision)?;
        let view = if op == "CampaignRetry" {
            let keys = c.keys(&self.hosts, &self.server, &self.user);
            c.retry(&self.hosts, string(&v["uuid"]), &keys)?
        } else {
            match string(&v["choice"]) {
                "go" => c.decide(true)?,
                "stop" => c.decide(false)?,
                _ => return Err("Choisissez de poursuivre ou de vous arrêter.".into()),
            }
        };
        Ok(self.suivre_campagne(view))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coffre::essais::abimer;
    const SERVER: &str = "https://wapt.exemple.invalid";
    fn hosts() -> Vec<Value> {
        (0..4)
            .map(|i| {
                json!({"uuid":format!("A0000000-0000-4000-8000-{i:012}"),"name":format!("PC-{i}"),
                "fqdn":format!("pc-{i}.example.invalid"),"reachable":true})
            })
            .collect()
    }
    fn session(hosts: Vec<Value>, revision: u64) -> Session {
        Session { server: SERVER.into(), user: "pilote".into(), hosts: hosts.into(), revision, ..Default::default() }
    }
    fn simulated(revision: u64) -> (Session, Value) {
        let request = json!({"indices":[0,1,2,3],"revision":revision,"pilot":1,"size":50,"online":false,"mode":"order",
            "packages":["outil"],"id":"x","wave":0,"package":0});
        let mut s = session(hosts(), revision);
        let read = || Ok(vec![json!({"package":"outil","version":"1-1"})]);
        s.campaign = Some(super::super::Campaign::create(&request, &s.hosts, revision, "x".into(), read).unwrap());
        (s, request)
    }
    fn ask(s: &mut Session, request: &Value, op: &str) -> Res<Value> {
        let mut v = request.clone();
        v["op"] = json!(op);
        s.conduire(&v)
    }

    #[test]
    fn une_campagne_se_garde_se_retrouve_et_s_efface() {
        let (mut s, request) = simulated(7);
        assert_eq!(s.campagne_gardee(), Value::Null);
        assert_eq!(ask(&mut s, &request, "CampaignRestore").unwrap_err(), NONE);
        let mut late = request.clone();
        late["revision"] = json!(6);
        assert!(ask(&mut s, &late, "CampaignKeep").is_err());
        let kept = ask(&mut s, &request, "CampaignKeep").unwrap()["keptCampaign"].clone();
        assert_eq!((&kept["packages"], &kept["hosts"], &kept["title"], &kept["waves"]), (&json!(["outil"]), &json!(4), &json!("Pilote"), &json!(2)));
        assert!(!kept.to_string().contains("PC-"), "Le bandeau ne nomme aucun poste");
        // Un autre compte ne la voit pas.
        let mut other = session(hosts(), 7);
        other.user = "autre".into();
        assert_eq!(other.campagne_gardee(), Value::Null);
        // Nouvelle ouverture : un poste parti, un renommé, un dont l’identité est partagée.
        let mut fleet = hosts();
        fleet.remove(1);
        fleet[1]["name"] = json!("PC-9");
        fleet[1]["fqdn"] = json!("pc-9.example.invalid");
        let mut twin = fleet[2].clone();
        twin["name"] = json!("PC-8");
        fleet.push(twin);
        let mut s = session(fleet, 12);
        assert!(ask(&mut s, &json!({"revision":11}), "CampaignRestore").is_err());
        let back = ask(&mut s, &json!({"revision":12}), "CampaignRestore").unwrap();
        assert_eq!((&back["indices"], &back["packages"], &back["settings"]["pilot"]), (&json!([0]), &json!(["outil"]), &json!(1)));
        assert_eq!(back["out"], json!([{"name":"PC-1","reason":"Absent du relevé"},{"name":"PC-2","reason":"Renommé"},
            {"name":"PC-3","reason":"Identité partagée par plusieurs fiches"}]));
        // Plus personne : la campagne reste gardée, rien n’est simulé.
        let mut empty = session(vec![], 13);
        assert!(ask(&mut empty, &json!({"revision":13}), "CampaignRestore").is_err());
        assert_ne!(empty.campagne_gardee(), Value::Null);
        assert_eq!(ask(&mut s, &json!({}), "CampaignForget").unwrap()["keptCampaign"], Value::Null);
        assert_eq!(s.campagne_gardee(), Value::Null);
    }
    #[test]
    fn tout_effacer_vaut_aussi_pour_la_campagne_ouverte() {
        let (mut s, request) = simulated(7);
        ask(&mut s, &request, "CampaignKeep").unwrap();
        s.admin(&json!({"op":"LocalErase"}), || false, |_| {}).unwrap();
        s.suivre_campagne(json!({}));
        assert_eq!(s.campagne_gardee(), Value::Null, "La relecture suivante ne récrit rien");
    }
    #[test]
    fn un_fichier_abime_se_dit_et_n_est_pas_une_absence() {
        let (mut s, request) = simulated(3);
        ask(&mut s, &request, "CampaignKeep").unwrap();
        abimer(Usage::Campagnes, &owner(SERVER, "pilote"));
        assert_eq!(s.campagne_gardee()["issue"], UNREADABLE);
        s.campagne_off = true;
        assert_eq!(s.campagne_gardee(), Value::Null);
    }
    #[test]
    fn seule_une_tache_d_installation_encore_attendue_leve_un_doute() {
        let task = |kind: &str, package: &str| json!({"kind":kind,"package":package});
        let file = |running: Value, pending: Value| json!({"running":running,"pending":pending,"done":[task("Installation", "outil")]});
        assert!(attendue(&file(task("Installation", "OUTIL"), json!([])), "outil"));
        assert!(attendue(&file(Value::Null, json!([task("Audit", "x"), task("Installation", "outil")])), "outil"));
        assert!(!attendue(&file(task("Désinstallation", "outil"), json!([task("Installation", "outil-2")])), "outil"));
    }
}
