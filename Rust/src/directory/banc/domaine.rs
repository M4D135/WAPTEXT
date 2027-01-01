//! Le domaine fictif des essais. Toutes les identités, unités et valeurs sont
//! inventées. Les droits distinguent un technicien délégué, sa session Windows
//! et un profil restreint aux informations publiques.
use super::annuaire::{self, filetime, guid, jeu, schema, Annuaire, Controleur};
use super::droits::{self, Regle};
use serde_json::json;
use time::Duration;

pub(crate) const RACINE: &str = "DC=wxdemo,DC=local";
pub(crate) const PERIMETRE: &str =
    "OU=990001-DEMO Exempleville,OU=Entreprise Test,DC=wxdemo,DC=local";
/// Compte de la session Windows, puis profils du carnet de comptes.
pub(crate) const SESSION: &str = "tech.session";
pub(crate) const DELEGUE: &str = "WXDEMO\\tech.delegue";
pub(crate) const RESTREINT: &str = "WXDEMO\\tech.restreint";
pub(crate) const SECURITE_GLOBALE: i32 = -2147483646;
pub(crate) const DIFFUSION: i32 = 2;

pub(crate) fn sous(chemin: &str) -> String {
    if chemin.is_empty() {
        PERIMETRE.into()
    } else {
        format!("{chemin},{PERIMETRE}")
    }
}
pub(crate) fn accueil(nom: &str) -> String {
    sous(&format!("CN={nom},OU=Accueil,OU=Utilisateurs"))
}
pub(crate) fn technique(nom: &str) -> String {
    sous(&format!("CN={nom},OU=Technique,OU=Utilisateurs"))
}
pub(crate) fn archive(nom: &str) -> String {
    sous(&format!("CN={nom},OU=Archives,OU=Groupes"))
}
pub(crate) fn application(nom: &str) -> String {
    sous(&format!("CN={nom},OU=Applications,OU=Groupes"))
}

/// Groupe des techniciens délégués sur la branche.
pub(crate) const SUPPORT: &str = "CN=GG Support annuaire,OU=Administration,DC=wxdemo,DC=local";
/// Un compte ou un groupe de plus dans l’unité donnée, avec son propre SID.
pub(crate) fn ajouter(parent: &str, nom: &str, classe: &str, compte: &str) -> String {
    annuaire::avec(|a| ajouter_dans(a, parent, nom, classe, compte))
}
pub(crate) fn ajouter_dans(a: &mut Annuaire, parent: &str, nom: &str, classe: &str, compte: &str) -> String {
    let parent = a.trouver(parent).expect("unité");
    let rid = 5000 + a.enfants(parent).len() as u32 + compte.len() as u32 * 100;
    let id = a.creer(parent, "CN", nom, classe);
    let dn = a.dn(id).expect("chemin");
    a.poser_octets(&dn, "objectSid", vec![droits::du_domaine(rid)]);
    a.poser(&dn, "sAMAccountName", &[compte]);
    if classe == "user" {
        a.poser(&dn, "userAccountControl", &["512"]);
    } else {
        a.poser(&dn, "groupType", &[&SECURITE_GLOBALE.to_string()]);
    }
    dn
}
/// Rendre un attribut illisible aux techniciens délégués, comme une
/// délégation incomplète. La valeur existe toujours sur le serveur.
pub(crate) fn masquer(dn: &str, attribut: &str) {
    refuser(dn, |qui| Regle::refuse(qui, droits::LIRE).sur(schema(attribut)));
}
/// Même effet, mais la liste de contrôle contient aussi une entrée visant la
/// classe. La console ne peut plus prouver ce que ce compte a le droit de lire.
pub(crate) fn voiler(dn: &str, classe: &str, attribut: &str) {
    masquer(dn, classe);
    masquer(dn, attribut);
}
/// Retirer tout droit de modifier un objet, comme un changement de rôle.
pub(crate) fn retirer_delegation(dn: &str) {
    use droits::*;
    refuser(dn, |qui| Regle::refuse(qui, ECRIRE | CREER | SUPPRIMER | SUPPRIMER_ENFANT));
}
/// Rendre un objet invisible aux techniciens. Il existe toujours.
pub(crate) fn cacher(dn: &str) {
    refuser(dn, |qui| Regle::refuse(qui, droits::VOIR));
    let parent = crate::directory::split_dn(dn).expect("parent").1;
    refuser(parent, |qui| Regle::refuse(qui, droits::LISTER));
}
/// Retirer l’écriture d’un seul attribut, comme une délégation plus fine.
pub(crate) fn refuser_ecriture(dn: &str, attribut: &str) {
    refuser(dn, |qui| Regle::refuse(qui, droits::ECRIRE).sur(schema(attribut)));
}
/// Verrouiller un compte et remplir le journal du PDC. Chaque événement donne
/// son ancienneté en minutes, puis le poste appelant ou `None` pour un échec Kerberos.
pub(crate) fn verrouiller(dn: &str, evenements: &[(i64, Option<&str>)]) {
    annuaire::avec(|a| {
        let sid = a.fiche(a.trouver(dn).expect("compte")).and_then(|f| f.sid()).expect("identité");
        let now = crate::clock::utc();
        let lignes = evenements.iter().map(|(minutes, poste)| annuaire::Audit {
            echec: poste.is_none(),
            sid: sid.clone(),
            date: now - Duration::minutes(*minutes),
            poste: poste.unwrap_or_default().into(),
        });
        let pdc = a.pdc.clone();
        let dc = a.controleurs.iter_mut().find(|c| Some(&c.nom) == pdc.as_ref()).expect("PDC");
        dc.journal.get_or_insert_default().extend(lignes);
        a.poser(dn, "lockoutTime", &[&filetime(now).to_string()]);
        a.ecritures.clear();
    });
}
/// Identifiant de sécurité écrit d’un objet du domaine.
pub(crate) fn identifiant(dn: &str) -> String {
    let sid = annuaire::avec(|a| a.fiche(a.trouver(dn).expect("objet")).and_then(|f| f.sid()));
    crate::directory::lockouts::sid_text(&sid.expect("identité")).expect("SID")
}
/// Un geste audité par un seul contrôleur, il y a tant de minutes.
pub(crate) fn auditer(dc: usize, id: u64, minutes: i64, champs: &[(&'static str, &str)]) {
    let mut lus = vec![("SubjectUserName", "tech.delegue".to_owned()), ("SubjectDomainName", "WXDEMO".to_owned())];
    lus.extend(champs.iter().map(|(cle, valeur)| (*cle, (*valeur).to_owned())));
    annuaire::avec(|a| {
        a.controleurs[dc].gestes.push(annuaire::Trace {
            id,
            date: crate::clock::utc() - Duration::minutes(minutes),
            champs: lus,
        })
    });
}
pub(crate) fn refuser(dn: &str, regle: impl FnOnce(droits::Sid) -> Regle) {
    annuaire::avec(|a| {
        let qui = a.fiche(a.trouver(SUPPORT).expect("support")).and_then(|f| f.sid());
        a.regle(dn, regle(qui.expect("identité")));
    });
}

/// Stratégies d’exemple.
pub(crate) const A: &str = "aaaaaaaa-0000-4000-8000-000000000001";
pub(crate) const B: &str = "bbbbbbbb-0000-4000-8000-000000000002";

/// Deux stratégies, l’une imposée en haut de la branche des postes, l’autre liée à un site.
pub(crate) fn strategies() {
    annuaire::avec(|a| {
        let racine = a.trouver(RACINE).unwrap();
        let systeme = a.creer(racine, "CN", "System", "container");
        let dossier = a.creer(systeme, "CN", "Policies", "container");
        for (id, titre) in [(A, "Demo Impression"), (B, "Demo Énergie")] {
            let fiche = a.creer(dossier, "CN", &format!("{{{id}}}"), "groupPolicyContainer");
            let dn = a.dn(fiche).unwrap();
            a.poser(&dn, "displayName", &[titre]);
        }
        let lien = |id: &str, options: u8| format!("[LDAP://CN={{{id}}},CN=Policies,CN=System,{RACINE};{options}]");
        a.poser(&sous("OU=990_AA,OU=SITES,OU=WINDOWS 11,OU=Postes"), "gPLink", &[&lien(A, 0)]);
        a.poser(&sous("OU=Postes"), "gPLink", &[&lien(B, 2)]);
    });
}

/// Mot de passe et clés inventés : aucun essai ne doit les retrouver dans une réponse.
pub(crate) const MOT: &str = "Fictif-Opale-7";
pub(crate) const CLE: &str = "000011-000022-000033-000044-000055-000066-000077-000088";
/// Un poste sous Windows LAPS avec deux clés BitLocker, son voisin sous l’ancien LAPS.
pub(crate) fn secrets() {
    annuaire::avec(|a| {
        let site = "OU=990_AA,OU=SITES,OU=WINDOWS 11,OU=Postes";
        let fin = filetime(crate::clock::utc() + Duration::days(20)).to_string();
        let poste = sous(&format!("CN=P990001AA123001,{site}"));
        a.poser(&poste, "msLAPS-PasswordExpirationTime", &[&fin]);
        a.poser(&poste, "msLAPS-Password", &[&json!({"n":"admin-fictif","p":MOT,"t":"1"}).to_string()]);
        a.poser(&sous(&format!("CN=P990001AA123002,{site}")), "ms-Mcs-AdmPwdExpirationTime", &[&fin]);
        let id = a.trouver(&poste).expect("poste");
        for (n, valeur) in [(1u8, CLE), (2, "pas-une-clef")] {
            let cle = a.creer(id, "CN", &format!("2026-12-0{n}T08:00:00-00:00{{{n}}}"), "msFVE-RecoveryInformation");
            let dn = a.dn(cle).expect("clé");
            a.poser_octets(&dn, "msFVE-RecoveryGuid", vec![[&[n, 0, 0, 0xA0][..], &[7; 12]].concat()]);
            a.poser(&dn, "msFVE-RecoveryPassword", &[valeur]);
            a.dater(&dn, 40 - i64::from(n));
        }
        a.ecritures.clear();
    });
}

/// Fonction facultative du domaine. L’objet existe toujours, éteint au départ.
const OPTION: &str = "CN=Recycle Bin Feature,CN=Optional Features,CN=Directory Service,CN=Windows NT,CN=Services,CN=Configuration,DC=wxdemo,DC=local";
/// Corbeille activée, avec un compte à deux groupes, un poste, un groupe et une unité
/// supprimée après son occupant.
pub(crate) fn corbeille() {
    annuaire::avec(|a| {
        if a.corbeille() {
            return;
        }
        a.poser(OPTION, "msDS-EnabledFeatureBL", &[&format!("CN=Partitions,CN=Configuration,{RACINE}")]);
        for nom in ["GG Accueil", "GG Mobile"] {
            a.membre(&application(nom), &sous("CN=Jetable Inactif,OU=Essais"), true);
        }
        a.membre(&sous("CN=GG Jetable,OU=Essais"), &sous("CN=Voisin Témoin,OU=Essais"), true);
        for objet in [
            "CN=Jetable Inactif,OU=Essais",
            "CN=GG Jetable,OU=Essais",
            "CN=P990001BB123001,OU=990_BB,OU=SITES,OU=WINDOWS 11,OU=Postes",
            "CN=Jetable Actif,OU=Unité pleine,OU=Essais",
            "OU=Unité pleine,OU=Essais",
        ] {
            let id = a.trouver(&sous(objet)).unwrap_or_else(|| panic!("{objet}"));
            a.jeter(id);
        }
        a.ecritures.clear();
    });
}

struct Chantier(Annuaire, u32);
impl Chantier {
    fn objet(&mut self, parent: &str, rdn: &str, classe: &str) -> String {
        let id = self
            .0
            .trouver(parent)
            .unwrap_or_else(|| panic!("parent absent : {parent}"));
        let (genre, nom) = rdn.split_once('=').expect("nom relatif");
        let id = self.0.creer(id, genre, nom, classe);
        self.0.dn(id).expect("chemin")
    }
    fn unite(&mut self, parent: &str, nom: &str) -> String {
        self.objet(parent, &format!("OU={nom}"), "organizationalUnit")
    }
    fn sid(&mut self, dn: &str, rid: Option<u32>) {
        let rid = rid.unwrap_or_else(|| {
            self.1 += 1;
            self.1
        });
        self.0
            .poser_octets(dn, "objectSid", vec![droits::du_domaine(rid)]);
    }
    fn utilisateur(&mut self, parent: &str, nom: &str, compte: &str, controle: u32) -> String {
        let dn = self.objet(parent, &format!("CN={nom}"), "user");
        self.sid(&dn, None);
        let now = crate::clock::utc();
        for (cle, valeur) in [
            ("sAMAccountName", compte.to_owned()),
            ("displayName", nom.to_owned()),
            ("userPrincipalName", format!("{compte}@wxdemo.local")),
            ("userAccountControl", controle.to_string()),
            ("primaryGroupID", "513".into()),
            ("pwdLastSet", filetime(now - Duration::days(30)).to_string()),
            ("accountExpires", i64::MAX.to_string()),
            (
                "lastLogonTimestamp",
                filetime(now - Duration::days(3)).to_string(),
            ),
        ] {
            self.0.poser(&dn, cle, &[&valeur]);
        }
        dn
    }
    fn groupe(&mut self, parent: &str, nom: &str, genre: i32, rid: Option<u32>) -> String {
        let dn = self.objet(parent, &format!("CN={nom}"), "group");
        self.sid(&dn, rid);
        self.0.poser(&dn, "sAMAccountName", &[nom]);
        self.0.poser(&dn, "groupType", &[&genre.to_string()]);
        dn
    }
    fn poste(&mut self, parent: &str, nom: &str) -> String {
        let dn = self.objet(parent, &format!("CN={nom}"), "computer");
        self.sid(&dn, None);
        for (cle, valeur) in [
            ("sAMAccountName", format!("{nom}$")),
            ("dNSHostName", format!("{nom}.wxdemo.local")),
            ("userAccountControl", "4096".into()),
            ("primaryGroupID", "515".into()),
            ("operatingSystem", "Windows 11 Professionnel".into()),
        ] {
            self.0.poser(&dn, cle, &[&valeur]);
        }
        dn
    }
}

/// Définition de schéma d’un attribut texte Unicode à valeur unique.
fn definir(c: &mut Chantier, schema_dn: &str, nom: &str, haut: Option<u32>) {
    // Le nom de la définition est son nom LDAP, choix du banc.
    let dn = c.objet(schema_dn, &format!("CN={nom}"), "attributeSchema");
    for (cle, valeur) in [
        ("lDAPDisplayName", nom),
        ("attributeSyntax", "2.5.5.12"),
        ("oMSyntax", "64"),
        ("isSingleValued", "TRUE"),
        ("searchFlags", "0"),
        ("rangeLower", "1"),
    ] {
        c.0.poser(&dn, cle, &[valeur]);
    }
    if let Some(max) = haut {
        c.0.poser(&dn, "rangeUpper", &[&max.to_string()]);
    }
    c.0.poser_octets(&dn, "schemaIDGUID", vec![schema(nom).to_vec()]);
    if let Some(set) = jeu(nom) {
        c.0.poser_octets(&dn, "attributeSecurityGUID", vec![set.to_vec()]);
    }
}

/// Construire et installer le domaine sur le fil courant.
pub(crate) fn installer() {
    use droits::*;
    let mut c = Chantier(Annuaire::nouveau("wxdemo.local", SESSION), 1100);
    c.0.planter(RACINE, "domainDNS");
    for (cle, valeur) in [
        ("minPwdLength", "12"),
        ("pwdHistoryLength", "24"),
        ("minPwdAge", "-864000000000"),
        ("maxPwdAge", "-77760000000000"),
        ("pwdProperties", "1"),
    ] {
        c.0.poser(RACINE, cle, &[valeur]);
    }

    let comptes = c.objet(RACINE, "CN=Users", "container");
    c.groupe(&comptes, "Utilisateurs du domaine", SECURITE_GLOBALE, Some(513));
    c.groupe(&comptes, "Ordinateurs du domaine", SECURITE_GLOBALE, Some(515));
    let administration = c.unite(RACINE, "Administration");
    let support = c.groupe(&administration, "GG Support annuaire", SECURITE_GLOBALE, None);
    for (nom, compte, delegue) in [
        ("Session technicien", SESSION, true),
        ("Technicien délégué", "tech.delegue", true),
        ("Technicien restreint", "tech.restreint", false),
    ] {
        let dn = c.utilisateur(&administration, nom, compte, 512);
        if delegue {
            c.0.membre(&support, &dn, true);
        }
    }
    let support = c.0.fiche(c.0.trouver(&support).expect("support")).expect("support");
    let support = support.sid().expect("identité du support");

    // Configuration, schéma et contrôleurs.
    let config = c.objet(RACINE, "CN=Configuration", "container");
    let mut option = config.clone();
    for nom in ["Services", "Windows NT", "Directory Service", "Optional Features", "Recycle Bin Feature"] {
        option = c.objet(&option, &format!("CN={nom}"), "container");
    }
    assert_eq!(option, OPTION);
    let schema_dn = c.objet(&config, "CN=Schema", "container");
    definir(&mut c, &schema_dn, "description", Some(1024));
    definir(&mut c, &schema_dn, "info", Some(1024));
    definir(&mut c, &schema_dn, "employeeID", Some(16));
    definir(&mut c, &schema_dn, "employeeType", Some(256));
    // Les champs courants de la fiche. Seuls leurs identifiants sont lus.
    let courants = crate::directory::account_edit::FIELDS.iter().map(|f| f.2);
    for nom in courants.filter(|nom| *nom != "description") {
        definir(&mut c, &schema_dn, nom, None);
    }
    // Les extensions 8 à 15 manquent, comme sur un domaine sans messagerie.
    for n in 1..=7 {
        definir(&mut c, &schema_dn, &format!("extensionAttribute{n}"), Some(1024));
    }
    // Lus par la revue des comptes. Seuls leurs identifiants servent.
    for nom in ["manager", "servicePrincipalName", "adminCount", "msDS-AllowedToDelegateTo"] {
        if c.0.trouver(&format!("CN={nom},{schema_dn}")).is_none() {
            definir(&mut c, &schema_dn, nom, None);
        }
    }
    let sites = c.objet(&config, "CN=Sites", "container");
    let demo = c.objet(&sites, "CN=Demo", "container");
    let serveurs = c.objet(&demo, "CN=Servers", "container");
    let etats = |arrete: Option<(&str, &str)>| {
        crate::directory::lockouts::health::SERVICES
            .iter()
            .map(|nom| {
                let etat = arrete
                    .filter(|(cible, _)| cible == nom)
                    .map_or("En cours", |(_, etat)| etat);
                ((*nom).to_owned(), etat.to_owned())
            })
            .collect::<Vec<_>>()
    };
    let lien = |partenaire: &str, echecs: u32, code: u32| {
        json!({"partner":partenaire,"failures":echecs,"code":code,
            "success":"30/12/2026 · 08:00:00 UTC","attempt":"30/12/2026 · 08:15:00 UTC"})
    };
    for (nom, services, voisins) in [
        (
            "srv-demo1",
            etats(None),
            Some(vec![lien("srv-demo2.wxdemo.local", 0, 0)]),
        ),
        (
            "srv-demo2",
            etats(Some(("DFSR", "Arrêté"))),
            Some(vec![lien("srv-demo1.wxdemo.local", 3, 8453)]),
        ),
        ("srv-demo3", etats(Some(("DNS", "Accès refusé"))), None),
    ] {
        let serveur = c.objet(&serveurs, &format!("CN={nom}"), "container");
        let ntds = c.objet(&serveur, "CN=NTDS Settings", "nTDSDSA");
        let instance = annuaire::empreinte(&format!("instance {nom}"));
        c.0.poser_octets(&ntds, "invocationId", vec![instance.to_vec()]);
        c.0.controleurs.push(Controleur {
            nom: format!("{nom}.wxdemo.local"),
            joignable: true,
            synchronise: true,
            catalogue: true,
            services,
            voisins,
            journal: Some(vec![]),
            gestes: vec![],
            debut: Some(crate::clock::utc() - Duration::days(60)),
        });
    }
    c.0.pdc = Some("srv-demo1.wxdemo.local".into());

    // Branche gérée par la console.
    let entreprise = c.unite(RACINE, "Entreprise Test");
    c.unite(&entreprise, "Hors périmètre");
    let demo = c.unite(&entreprise, "990001-DEMO Exempleville");
    let postes = c.unite(&demo, "Postes");
    let win11 = c.unite(&postes, "WINDOWS 11");
    let sites = c.unite(&win11, "SITES");
    let site_a = c.unite(&sites, "990_AA");
    let site_b = c.unite(&sites, "990_BB");
    let annexe = c.unite(&postes, "Annexe");
    c.unite(&annexe, "WINDOWS 11");
    c.unite(&postes, "Staging");
    c.poste(&site_a, "P990001AA123001");
    c.poste(&site_a, "P990001AA123002");
    c.poste(&site_b, "P990001BB123001");

    let utilisateurs = c.unite(&demo, "Utilisateurs");
    let accueil = c.unite(&utilisateurs, "Accueil");
    let technique = c.unite(&utilisateurs, "Technique");
    let groupes = c.unite(&demo, "Groupes");
    let applications = c.unite(&groupes, "Applications");
    let archives = c.unite(&groupes, "Archives");
    let essais = c.unite(&demo, "Essais");

    let camille = c.utilisateur(&accueil, "Camille Exemple", "camille.exemple", 512);
    for (cle, valeur) in [
        ("givenName", "Camille"),
        ("sn", "Exemple"),
        ("title", "Accueil"),
        ("department", "Accueil"),
        ("employeeID", "DEMO-001"),
        ("info", "Badge fictif"),
    ] {
        c.0.poser(&camille, cle, &[valeur]);
    }
    // Sans préauthentification, mot de passe facultatif et sans échéance.
    let dominique = c.utilisateur(
        &accueil,
        "Dominique Essai",
        "dominique.essai",
        512 | 0x20 | 0x1_0000 | 0x40_0000,
    );
    let sacha = c.utilisateur(&technique, "Sacha Démo", "sacha.demo", 512);
    let morgan = c.utilisateur(&technique, "Morgan Relais", "morgan.relais", 512);
    c.0.poser(&camille, "manager", &[&sacha]);

    let gg_accueil = c.groupe(&applications, "GG Accueil", SECURITE_GLOBALE, None);
    let gg_metier = c.groupe(&applications, "GG Métier", SECURITE_GLOBALE, None);
    let gg_vide = c.groupe(&applications, "GG Vide", SECURITE_GLOBALE, None);
    let gg_mobile = c.groupe(&applications, "GG Mobile", SECURITE_GLOBALE, None);
    c.0.poser(&gg_vide, "description", &["Aucun membre au départ"]);
    c.0.membre(&gg_accueil, &camille, true);
    c.0.membre(&gg_accueil, &dominique, true);
    c.0.membre(&gg_metier, &gg_accueil, true);
    c.0.membre(&gg_mobile, &camille, true);
    c.0.membre(&gg_mobile, &sacha, true);
    // Un groupe principal du périmètre. Active Directory ne l’inscrit ni dans
    // member ni dans memberOf.
    let equipe = c.groupe(&applications, "GG Équipe", SECURITE_GLOBALE, Some(1900));
    c.0.membre(&equipe, &sacha, true);
    let alex = c.utilisateur(&technique, "Alex Principal", "alex.principal", 512);
    c.0.poser(&alex, "primaryGroupID", &["1900"]);
    // Un groupe connu par son identifiant, un homonyme et un simple indice.
    let gg_relais = c.groupe(&applications, "GG Relais", SECURITE_GLOBALE, None);
    c.0.membre(&gg_relais, &morgan, true);
    let connu = c.groupe(&archives, "Pilotage du domaine", SECURITE_GLOBALE, Some(512));
    let homonyme = c.groupe(&archives, "Admins du domaine", SECURITE_GLOBALE, None);
    let marque = c.groupe(&archives, "GG Ancien pilotage", SECURITE_GLOBALE, None);
    c.0.poser(&marque, "adminCount", &["1"]);
    for groupe in [&connu, &homonyme, &marque] {
        c.0.membre(groupe, &gg_relais, true);
    }
    // Hors du périmètre : le lien existe, la console ne doit pas le suivre.
    let dehors = c.unite(&administration, "Groupes voisins");
    let voisin = c.groupe(&dehors, "GG Voisin", SECURITE_GLOBALE, None);
    c.0.membre(&voisin, &gg_accueil, true);

    let pleine = c.unite(&essais, "Unité pleine");
    c.utilisateur(&pleine, "Jetable Actif", "jetable.actif", 512);
    c.utilisateur(&essais, "Jetable Inactif", "jetable.inactif", 514);
    c.utilisateur(&essais, "Voisin Témoin", "voisin.temoin", 514);
    c.groupe(&essais, "GG Jetable", DIFFUSION, None);

    // Droits. Chacun voit l’arborescence et les informations publiques.
    let ouverts = [
        "e48d0154-bcf8-11d1-8702-00c04fb96050",
        "59ba2f42-79a2-11d0-9020-00c04fc2d3cf",
        "77b5b886-944a-11d1-aebd-0000f80367c1",
    ];
    let mut regles = vec![
        Regle::permet(authentifies(), LISTER | VOIR | LIRE_DROITS).transmise(),
        Regle::permet(administrateurs(), TOUT).transmise(),
        Regle::permet(support.clone(), LIRE).transmise(),
    ];
    regles.extend(
        ouverts
            .iter()
            .map(|set| Regle::permet(authentifies(), LIRE).sur(guid(set).unwrap()).transmise()),
    );
    c.0.regler(RACINE, regles);
    c.0.regler(
        &config,
        vec![Regle::permet(authentifies(), LIRE | LISTER | VOIR).transmise()],
    );
    let mut delegation = vec![Regle::permet(support.clone(), ECRIRE | SUPPRIMER).transmise()];
    for classe in ["user", "computer", "group", "organizationalUnit"] {
        delegation.push(
            Regle::permet(support.clone(), CREER | SUPPRIMER_ENFANT)
                .sur(schema(classe))
                .transmise(),
        );
    }
    c.0.regler(PERIMETRE, delegation);
    // Un refus direct de supprimer les enfants, comme l’option d’AD.
    c.0.regler(
        &groupes,
        vec![Regle::refuse(tout_le_monde(), SUPPRIMER_ENFANT)],
    );
    let mut tous = vec![RACINE.to_owned()];
    while let Some(dn) = tous.pop() {
        c.0.dater(&dn, 200);
        let id = c.0.trouver(&dn).expect("fiche");
        tous.extend(c.0.enfants(id).into_iter().filter_map(|id| c.0.dn(id)));
    }
    c.0.ecritures.clear();
    annuaire::installer(c.0);
}
