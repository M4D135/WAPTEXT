//! Console sans fenêtre. Les messages de l’interface traversent le vrai
//! routeur, le vrai répartiteur, puis le vrai contrôleur avec ses interrupteurs,
//! ses confirmations et ses contrôles natifs. Seuls l’annuaire et Windows sont
//! simulés.
use super::{annuaire, domaine, wldap};
use crate::{
    controller::{Controller, Evenement, Moteur},
    Launch,
};
use serde_json::{json, Value};
use std::{
    path::Path,
    sync::mpsc::{channel, Receiver},
    time::Duration,
};

pub(crate) struct Console {
    hote: Moteur<'static>,
    fins: Receiver<Evenement>,
    recus: Receiver<String>,
    /// Numéro de la dernière demande, comme la page en donne un à chacune.
    numero: u64,
    /// Dernière page de l’annuaire affichée.
    pub(crate) page: String,
    /// Ce que la dernière commande a laissé, vide si elle ne le dit pas.
    pub(crate) effet: String,
}
impl Console {
    /// Une fenêtre neuve sur un domaine fictif neuf.
    pub(crate) fn ouvrir() -> Self {
        crate::clock::remettre();
        domaine::installer();
        Self::rouvrir()
    }
    /// Une fenêtre neuve sur le domaine et le carnet déjà en place.
    pub(crate) fn rouvrir() -> Self {
        let (vue, recus) = channel();
        let hote = Controller::new(Path::new("."), Launch::default());
        let (hote, fins) = Moteur::en_ligne(hote, Default::default(), vue);
        let mut c = Self {
            hote,
            fins,
            recus,
            numero: 0,
            page: String::new(),
            effet: String::new(),
        };
        let r = c.dire(json!({"action":"Init"}));
        assert_eq!(r["ok"], true, "{r}");
        c.voir(json!({"op":"open"}));
        c
    }
    /// Un message, tel que la page l’envoie. Rend la réponse complète.
    pub(crate) fn dire(&mut self, message: Value) -> Value {
        let rid = self.envoyer(message);
        let mut reponses = self.relever();
        for r in &mut reponses {
            let sien = r.as_object_mut().expect("objet").remove("rid");
            assert_eq!(sien, Some(json!(rid)), "{r}");
        }
        reponses.retain(|r| r["action"] != "Progress");
        assert_eq!(reponses.len(), 1, "une seule réponse par demande : {reponses:?}");
        let r = reponses.remove(0);
        self.effet = crate::string(&r["effect"]).to_owned();
        if r["action"] == "Confirmation" {
            annoncee(&r["data"]);
        }
        r
    }
    /// Envoyer sans attendre la réponse. Rend le numéro de la demande.
    pub(crate) fn envoyer(&mut self, mut message: Value) -> u64 {
        self.numero += 1;
        message["rid"] = json!(self.numero);
        assert!(self.hote.traiter(Evenement::Message(message.to_string())));
        self.numero
    }
    /// Tout ce que la page a reçu depuis le dernier relevé, dans l’ordre.
    pub(crate) fn relever(&mut self) -> Vec<Value> {
        while let Ok(fin) = self.fins.try_recv() {
            self.hote.traiter(fin);
        }
        assert_eq!(wldap::fuites(), 0, "ressource WinLDAP non libérée");
        let lire = |texte: String| serde_json::from_str(&texte).expect("réponse JSON");
        self.recus.try_iter().map(lire).collect()
    }
    /// Une commande de l’annuaire rangée à tort parmi les lectures.
    pub(crate) fn forcer(&mut self, form: Value) -> Value {
        self.numero += 1;
        self.hote.forcer(self.numero, Self::studio(form));
        let mut recus = self.relever();
        assert_eq!(recus.len(), 1, "{recus:?}");
        recus.remove(0)
    }
    /// Postes connus de WAPT pendant cet essai.
    pub(crate) fn parc(&mut self, postes: Vec<Value>) {
        self.hote.parc(postes, 0);
    }
    /// Fonctions coupées dans Réglages.
    pub(crate) fn couper(&mut self, cles: &[&str]) {
        self.hote.console().disabled = json!(cles);
    }
    /// Garder les prochaines lectures en vol, puis les laisser finir.
    pub(crate) fn retenir(&mut self) {
        self.hote.retenir();
    }
    pub(crate) fn reprendre(&mut self) {
        self.hote.reprendre();
    }
    pub(crate) fn studio(form: Value) -> Value {
        json!({"action":"Studio","module":"Annuaire","form":form,"revision":0,"selected":[]})
    }
    /// Une commande de l’annuaire. Une demande de confirmation est une erreur.
    pub(crate) fn geste(&mut self, form: Value) -> Result<Value, String> {
        let r = self.dire(Self::studio(form));
        assert_ne!(r["action"], "Confirmation", "confirmation inattendue : {r}");
        self.lire(r)
    }
    fn lire(&mut self, mut r: Value) -> Result<Value, String> {
        if r["ok"] != true {
            return Err(crate::string(&r["error"]).to_owned());
        }
        if let Some(html) = r["data"]["html"].as_str() {
            self.page = html.to_owned();
        }
        Ok(r["data"].take())
    }
    pub(crate) fn voir(&mut self, form: Value) -> Value {
        let texte = form.to_string();
        self.geste(form)
            .unwrap_or_else(|e| panic!("{texte} refusé : {e}"))
    }
    /// Demander une écriture. Rend la question affichée avec son jeton.
    pub(crate) fn demander(&mut self, form: Value) -> Result<Value, String> {
        let r = self.dire(Self::studio(form));
        if r["ok"] == true {
            assert_eq!(r["action"], "Confirmation", "écriture sans confirmation : {r}");
        }
        self.lire(r)
    }
    /// Répondre à la question. `saisie` est le nom recopié par l’opérateur.
    pub(crate) fn repondre(
        &mut self,
        question: &Value,
        accord: bool,
        saisie: &str,
    ) -> Result<Value, String> {
        let r = self.dire(json!({"action":"Decision","token":question["token"],
            "approved":accord,"challenge":saisie}));
        self.lire(r)
    }
    pub(crate) fn confirmer(&mut self, op: &str) -> Result<Value, String> {
        let question = self.demander(json!({"op":op}))?;
        let saisie = crate::string(&question["challenge"]).to_owned();
        self.repondre(&question, true, &saisie)
    }
    /// Clé d’un bouton, retrouvée par son infobulle comme le ferait un clic.
    pub(crate) fn bouton(&self, op: &str, titre: &str) -> Option<String> {
        // Une liste arrive en feuille : ses boutons y gardent leur opération, leur clé et leur infobulle.
        for feuille in crate::feuille::sheets(&self.page) {
            let lignes = feuille["rows"].as_array().unwrap();
            let bouton = lignes.iter().flat_map(|l| l["c"].as_array().unwrap()).find(|c| {
                c["o"] == op && crate::string(&c["h"]).to_lowercase() == titre.to_lowercase()
            });
            if let Some(b) = bouton {
                return Some(crate::string(&b["k"]).to_owned());
            }
        }
        let titre = format!("title=\"{}\"", crate::studio::escape(titre));
        self.page
            .split("<button")
            .filter(|b| b.contains(&format!("data-op=\"{op}\"")))
            .filter_map(|b| b.split_once('>').map(|p| p.0))
            .find(|b| b.to_lowercase().contains(&titre.to_lowercase()))
            .and_then(|b| b.split_once("data-key=\""))
            .and_then(|(_, s)| s.split_once('"'))
            .map(|(cle, _)| cle.to_owned())
    }
    /// Lignes d’une liste, une case après l’autre, comme la page les montre.
    pub(crate) fn lignes(&self, liste: &str) -> Vec<String> {
        let feuilles = crate::feuille::sheets(&self.page);
        let lignes = feuilles.iter().filter(|f| f["id"] == liste).flat_map(|f| f["rows"].as_array().unwrap());
        let case = |c: &Value| crate::string(if c.is_object() { &c["t"] } else { c }).to_owned();
        lignes.map(|l| l["c"].as_array().unwrap().iter().map(case).collect::<Vec<_>>().join(" ")).collect()
    }
    /// Numéro proposé pour une valeur affichée dans une liste déroulante.
    pub(crate) fn choix(&self, liste: &str, libelle: &str) -> Option<String> {
        let (_, reste) = self.page.split_once(&format!("<select name=\"{liste}\""))?;
        let (options, _) = reste.split_once("</select>")?;
        let fin = format!(">{}</option>", crate::studio::escape(libelle));
        let (avant, _) = options.split_once(&fin)?;
        let (_, valeur) = avant.rsplit_once("value=\"")?;
        valeur.split_once('"').map(|(n, _)| n.to_owned())
    }
    /// Enregistrer un compte technicien puis l’utiliser, comme dans Profils.
    pub(crate) fn compte(&mut self, compte: &str) {
        // Comme la page : demander ce qui serait abandonné, puis le nommer.
        let attente = self.dire(json!({"action":"SaveAccount","preview":true}))["data"]["waiting"].take();
        let mut v = json!({"action":"SaveAccount","user":compte,"label":compte,
            "password":crate::directory::system::SESAME});
        if attente.as_array().is_some_and(|a| !a.is_empty()) {
            v["abandon"] = attente;
        }
        let r = self.dire(v);
        assert_eq!(r["ok"], true, "{r}");
        let comptes = r["data"]["accounts"].as_array().expect("carnet");
        let id = comptes.iter().find(|c| c["user"] == compte).expect("profil")["id"].clone();
        self.utiliser(crate::string(&id));
    }
    /// Changer de compte actif. Une chaîne vide rend la session Windows.
    pub(crate) fn utiliser(&mut self, id: &str) {
        let r = self.dire(json!({"action":"UseAccount","id":id}));
        assert_eq!(r["ok"], true, "{r}");
        self.voir(json!({"op":"open"}));
    }
    /// Déplier l’arborescence jusqu’à l’unité, puis l’ouvrir.
    pub(crate) fn brancher(&mut self, dn: &str) {
        let mut chemin = vec![dn.to_owned()];
        while !chemin[0].eq_ignore_ascii_case(domaine::PERIMETRE) {
            let parent = crate::directory::split_dn(&chemin[0]).expect("chemin").1;
            chemin.insert(0, parent.to_owned());
        }
        self.voir(json!({"op":"treeFold"}));
        self.voir(json!({"op":"branch","key":"0"}));
        self.voir(json!({"op":"tree"}));
        for unite in &chemin[1..] {
            let cle = self
                .bouton("branch", unite)
                .unwrap_or_else(|| panic!("unité absente de l’arbre : {unite}"));
            self.voir(json!({"op":"branch","key":cle}));
            self.voir(json!({"op":"tree"}));
        }
    }
    /// Ouvrir une fiche depuis la liste de son unité.
    pub(crate) fn fiche(&mut self, dn: &str) {
        let parent = crate::directory::split_dn(dn).expect("chemin").1.to_owned();
        self.brancher(&parent);
        self.voir(json!({"op":"list","kind":"all"}));
        self.relire(dn);
    }
    /// Relire une fiche de la liste affichée.
    pub(crate) fn relire(&mut self, dn: &str) {
        let cle = self
            .bouton("peek", dn)
            .unwrap_or_else(|| panic!("fiche absente de la liste : {dn}"));
        self.voir(json!({"op":"peek","key":cle}));
        self.voir(json!({"op":"detail"}));
    }
    /// Texte de la page, sans balises, pour des constats lisibles.
    pub(crate) fn texte(&self) -> String {
        let mut out = String::new();
        let mut dedans = false;
        for c in self.page.chars() {
            match c {
                '<' => dedans = true,
                '>' => {
                    dedans = false;
                    out.push(' ');
                }
                c if !dedans => out.push(c),
                _ => (),
            }
        }
        let out = out
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&#39;", "'")
            .replace("&amp;", "&");
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    }
    /// Texte affiché à partir du dernier titre donné, pour lire un seul bloc
    /// sans l’aide permanente qui le précède.
    pub(crate) fn bloc(&self, titre: &str, longueur: usize) -> String {
        let texte = self.texte();
        let debut = texte
            .rfind(titre)
            .unwrap_or_else(|| panic!("bloc absent : {titre}"));
        texte[debut..].chars().take(longueur).collect()
    }
    /// Temps qui passe sans message. La fenêtre appelle ce contrôle deux
    /// fois par seconde, le banc une fois par durée écoulée.
    pub(crate) fn patienter(&mut self, duree: Duration) {
        crate::clock::avancer(duree);
        self.hote.console().expire();
    }
}
/// Toute question dit ce qui va se passer, ce qui ne change pas et sa durée.
fn annoncee(question: &Value) {
    for liste in ["effects", "untouched"] {
        let lignes = question[liste].as_array();
        assert!(lignes.is_some_and(|l| !l.is_empty()), "{liste} : {question}");
    }
    let reste = question["expires"].as_u64().expect("durée");
    assert!((1..=120).contains(&reste), "{question}");
}
/// Écritures reçues par l’annuaire depuis le dernier appel.
pub(crate) fn ecritures() -> Vec<Value> {
    annuaire::avec(|a| std::mem::take(&mut a.ecritures))
}
