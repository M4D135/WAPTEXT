//! Magasin du serveur fictif : objets, liens, propriétés calculées, écritures
//! atomiques, pannes provoquées et journal de tout ce qui a été reçu.
//!
//! Quelques codes de refus ne sont pas décrits par les documents publiés. Ils
//! sont signalés « choix du banc » et la console doit tous les traiter comme
//! des refus sans modification.
use super::droits::{self, Regle, Sid};
use super::filtre::{self, Lecture};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use time::OffsetDateTime;

pub(crate) type Guid = [u8; 16];
pub(crate) type Ligne = Vec<(String, Vec<Vec<u8>>)>;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Syntaxe {
    Texte,
    Entier,
    Octets,
    /// DN enregistré tel quel.
    Nom,
    /// Lien vers un autre objet, suivi quand celui-ci est déplacé.
    Lien,
}
use Syntaxe::*;

#[derive(PartialEq)]
pub(crate) enum Portee {
    Base,
    Enfants,
    Branche,
}
pub(crate) struct Demande<'a> {
    pub(crate) hote: &'a str,
    pub(crate) operateur: &'a str,
    pub(crate) base: &'a str,
    pub(crate) portee: Portee,
    pub(crate) filtre: &'a str,
    pub(crate) clefs: &'a [String],
    pub(crate) descripteur: u8,
    /// Contrôle qui rend les objets supprimés visibles.
    pub(crate) supprimes: bool,
}
pub(crate) struct Modification {
    /// 0 ajout, 1 retrait, 2 remplacement.
    pub(crate) operation: u32,
    pub(crate) attribut: String,
    pub(crate) valeurs: Vec<Vec<u8>>,
}

// Jeux de propriétés de [MS-ADTS] 5.1.3.2.
const PUBLIC: &str = "e48d0154-bcf8-11d1-8702-00c04fb96050";
const PERSONNEL: &str = "77b5b886-944a-11d1-aebd-0000f80367c1";
const GENERAL: &str = "59ba2f42-79a2-11d0-9020-00c04fc2d3cf";
const COMPTE: &str = "4c164200-20c0-11d0-a768-00aa006e0529";
const CONNEXION: &str = "5f202010-79a5-11d0-9020-00c04fc2d4cf";
const APPARTENANCE: &str = "bc0ac240-79a9-11d0-9020-00c04fc2d4cf";
const DNS: &str = "72e39547-7b18-11d1-adef-00c04fd8d5cd";

struct Attribut {
    nom: &'static str,
    syntaxe: Syntaxe,
    unique: bool,
    jeu: &'static str,
    /// Classes qui l’acceptent en écriture : u, c, g, o. Vide si système.
    classes: &'static str,
}
const fn a(
    nom: &'static str,
    syntaxe: Syntaxe,
    unique: bool,
    jeu: &'static str,
    classes: &'static str,
) -> Attribut {
    Attribut {
        nom,
        syntaxe,
        unique,
        jeu,
        classes,
    }
}
const ATTRIBUTS: &[Attribut] = &[
    a("objectGUID", Octets, true, PUBLIC, ""),
    a("objectClass", Texte, false, PUBLIC, ""),
    a("objectCategory", Nom, true, PUBLIC, ""),
    a("distinguishedName", Nom, true, PUBLIC, ""),
    a("name", Texte, true, PUBLIC, "ucgo"),
    a("cn", Texte, true, PUBLIC, "ucg"),
    a("ou", Texte, true, PUBLIC, "o"),
    a("description", Texte, true, PUBLIC, "ucgo"),
    a("company", Texte, true, PUBLIC, "u"),
    a("department", Texte, true, PUBLIC, "u"),
    a("title", Texte, true, PUBLIC, "u"),
    a("givenName", Texte, true, PUBLIC, "u"),
    a("sn", Texte, true, PUBLIC, "u"),
    a("initials", Texte, true, PUBLIC, "u"),
    a("mail", Texte, true, PUBLIC, "ug"),
    a("manager", Lien, true, PUBLIC, "u"),
    a("directReports", Lien, false, PUBLIC, ""),
    a("userPrincipalName", Texte, true, PUBLIC, "u"),
    a("servicePrincipalName", Texte, false, PUBLIC, "uc"),
    a("systemFlags", Entier, true, PUBLIC, ""),
    a("msDS-AllowedToDelegateTo", Texte, false, PUBLIC, "uc"),
    a("allowedAttributesEffective", Texte, false, PUBLIC, ""),
    a("allowedChildClassesEffective", Texte, false, PUBLIC, ""),
    a("displayName", Texte, true, GENERAL, "ucg"),
    a("objectSid", Octets, true, GENERAL, ""),
    a("primaryGroupID", Entier, true, GENERAL, "uc"),
    a("sAMAccountName", Texte, true, GENERAL, "ucg"),
    a("sIDHistory", Octets, false, GENERAL, ""),
    // Schéma publié : street pour une unité, streetAddress pour une personne.
    a("street", Texte, true, PERSONNEL, "uo"),
    a("streetAddress", Texte, true, PERSONNEL, "u"),
    a("l", Texte, true, PERSONNEL, "uo"),
    a("st", Texte, true, PERSONNEL, "uo"),
    a("postalCode", Texte, true, PERSONNEL, "uo"),
    a("physicalDeliveryOfficeName", Texte, true, PERSONNEL, "uo"),
    a("telephoneNumber", Texte, true, PERSONNEL, "u"),
    a("mobile", Texte, true, PERSONNEL, "u"),
    a("facsimileTelephoneNumber", Texte, true, PERSONNEL, "u"),
    a("otherTelephone", Texte, false, PERSONNEL, "u"),
    a("otherMobile", Texte, false, PERSONNEL, "u"),
    a("otherFacsimileTelephoneNumber", Texte, false, PERSONNEL, "u"),
    a("info", Texte, true, PERSONNEL, "ug"),
    a("userAccountControl", Entier, true, COMPTE, "uc"),
    a("pwdLastSet", Entier, true, COMPTE, "uc"),
    a("accountExpires", Entier, true, COMPTE, "uc"),
    a("msDS-User-Account-Control-Computed", Entier, true, COMPTE, ""),
    a("msDS-UserPasswordExpiryTimeComputed", Entier, true, COMPTE, ""),
    a("lastLogonTimestamp", Entier, true, CONNEXION, ""),
    a("lastLogon", Entier, true, CONNEXION, ""),
    a("badPwdCount", Entier, true, CONNEXION, ""),
    a("badPasswordTime", Entier, true, CONNEXION, ""),
    a("member", Lien, false, APPARTENANCE, "g"),
    a("memberOf", Lien, false, APPARTENANCE, ""),
    a("dNSHostName", Texte, true, DNS, "c"),
    a("lockoutTime", Entier, true, "", "u"),
    a("adminCount", Entier, true, "", ""),
    a("isCriticalSystemObject", Texte, true, "", ""),
    a("isDeleted", Texte, true, "", ""),
    a("isRecycled", Texte, true, "", ""),
    a("lastKnownParent", Nom, true, "", ""),
    a("msDS-LastKnownRDN", Texte, true, "", ""),
    a("msDS-EnabledFeatureBL", Nom, false, "", ""),
    a("groupType", Entier, true, "", "g"),
    a("managedBy", Lien, true, "", "cgo"),
    a("managedObjects", Lien, false, "", ""),
    a("location", Texte, true, "", "c"),
    a("operatingSystem", Texte, true, "", "c"),
    a("tokenGroups", Octets, false, "", ""),
    a("nTSecurityDescriptor", Octets, true, "", ""),
    a("uSNChanged", Entier, true, "", ""),
    a("uSNCreated", Entier, true, "", ""),
    a("whenChanged", Texte, true, "", ""),
    a("whenCreated", Texte, true, "", ""),
    a("gPLink", Texte, true, "", "o"),
    a("gPOptions", Entier, true, "", "o"),
    a("msDS-ResultantPSO", Nom, true, "", ""),
    a("msDS-AllowedToActOnBehalfOfOtherIdentity", Octets, true, "", "uc"),
    a("employeeID", Texte, true, "", "u"),
    a("employeeType", Texte, true, "", "u"),
    a("extensionAttribute1", Texte, true, "", "u"),
    a("extensionAttribute2", Texte, true, "", "u"),
    a("extensionAttribute3", Texte, true, "", "u"),
    a("extensionAttribute4", Texte, true, "", "u"),
    a("extensionAttribute5", Texte, true, "", "u"),
    a("extensionAttribute6", Texte, true, "", "u"),
    a("extensionAttribute7", Texte, true, "", "u"),
    a("extensionAttribute8", Texte, true, "", "u"),
    a("extensionAttribute9", Texte, true, "", "u"),
    a("extensionAttribute10", Texte, true, "", "u"),
    a("extensionAttribute11", Texte, true, "", "u"),
    a("extensionAttribute12", Texte, true, "", "u"),
    a("extensionAttribute13", Texte, true, "", "u"),
    a("extensionAttribute14", Texte, true, "", "u"),
    a("extensionAttribute15", Texte, true, "", "u"),
    a("msLAPS-PasswordExpirationTime", Entier, true, "", "c"),
    a("msLAPS-Password", Texte, true, "", "c"),
    a("ms-Mcs-AdmPwdExpirationTime", Entier, true, "", "c"),
    a("msFVE-RecoveryGuid", Octets, true, "", ""),
    a("msFVE-RecoveryPassword", Texte, true, "", ""),
    a("schemaIDGUID", Octets, true, "", ""),
    a("attributeSecurityGUID", Octets, true, "", ""),
    a("invocationId", Octets, true, "", ""),
];
fn attribut(nom: &str) -> Option<&'static Attribut> {
    ATTRIBUTS.iter().find(|a| a.nom.eq_ignore_ascii_case(nom))
}

/// GUID écrit en texte. Les trois premiers champs sont en petit-boutiste.
pub(crate) fn guid(text: &str) -> Option<Guid> {
    let hex: String = text.chars().filter(|c| *c != '-').collect();
    if hex.len() != 32 || !hex.is_ascii() {
        return None;
    }
    let mut raw = [0u8; 16];
    for (i, out) in raw.iter_mut().enumerate() {
        *out = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok()?;
    }
    if text.contains('-') {
        raw[..4].reverse();
        raw[4..6].reverse();
        raw[6..8].reverse();
    }
    Some(raw)
}
/// Identifiant stable et fictif tiré d’un nom.
pub(crate) fn empreinte(nom: &str) -> Guid {
    let mut out = [0u8; 16];
    for (rang, part) in out.chunks_exact_mut(8).enumerate() {
        let mut h = 0xcbf2_9ce4_8422_2325u64 ^ (rang as u64 + 1);
        for b in nom.to_lowercase().bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
        part.copy_from_slice(&h.to_le_bytes());
    }
    out
}
/// schemaIDGUID. Valeurs publiées pour les classes et `member`.
pub(crate) fn schema(nom: &str) -> Guid {
    let connu = match nom.to_ascii_lowercase().as_str() {
        "user" => "bf967aba-0de6-11d0-a285-00aa003049e2",
        "computer" => "bf967a86-0de6-11d0-a285-00aa003049e2",
        "group" => "bf967a9c-0de6-11d0-a285-00aa003049e2",
        "organizationalunit" => "bf967aa5-0de6-11d0-a285-00aa003049e2",
        "container" => "bf967a8b-0de6-11d0-a285-00aa003049e2",
        "member" => "bf9679c0-0de6-11d0-a285-00aa003049e2",
        "memberof" => "bf967991-0de6-11d0-a285-00aa003049e2",
        "gplink" => "f30e3bbe-9ff0-11d1-b603-0000f80367c1",
        "gpoptions" => "f30e3bbf-9ff0-11d1-b603-0000f80367c1",
        other => return empreinte(other),
    };
    guid(connu).expect("GUID du schéma")
}
/// Jeu de propriétés d’un attribut, s’il en a un.
pub(crate) fn jeu(nom: &str) -> Option<Guid> {
    attribut(nom).and_then(|a| guid(a.jeu))
}
fn cibles(nom: &str) -> Vec<Guid> {
    std::iter::once(schema(nom)).chain(jeu(nom)).collect()
}

fn lignee(classe: &str) -> &'static [&'static str] {
    match classe {
        "user" => &["top", "person", "organizationalPerson", "user"],
        "computer" => &["top", "person", "organizationalPerson", "user", "computer"],
        "contact" => &["top", "person", "organizationalPerson", "contact"],
        "group" => &["top", "group"],
        "organizationalUnit" => &["top", "organizationalUnit"],
        "domainDNS" => &["top", "domain", "domainDNS"],
        "nTDSDSA" => &["top", "applicationSettings", "nTDSDSA"],
        "attributeSchema" => &["top", "attributeSchema"],
        "msFVE-RecoveryInformation" => &["top", "msFVE-RecoveryInformation"],
        "groupPolicyContainer" => &["top", "container", "groupPolicyContainer"],
        "msDS-PasswordSettings" => &["top", "msDS-PasswordSettings"],
        _ => &["top", "container"],
    }
}
fn nom_categorie(classe: &str) -> Option<&'static str> {
    Some(match classe.to_ascii_lowercase().as_str() {
        "person" | "user" | "contact" => "Person",
        "computer" => "Computer",
        "group" => "Group",
        "organizationalunit" => "Organizational-Unit",
        "container" => "Container",
        "domaindns" => "Domain-DNS",
        "ntdsdsa" => "NTDS-DSA",
        "attributeschema" => "Attribute-Schema",
        "grouppolicycontainer" => "Group-Policy-Container",
        "msds-passwordsettings" => "ms-DS-Password-Settings",
        _ => return None,
    })
}

/// Séparer le premier composant d’un DN en respectant les échappements.
fn couper(dn: &str) -> (&str, Option<&str>) {
    let mut protege = false;
    for (i, c) in dn.char_indices() {
        match c {
            _ if protege => protege = false,
            '\\' => protege = true,
            ',' => return (&dn[..i], Some(&dn[i + 1..])),
            _ => (),
        }
    }
    (dn, None)
}
fn valeur_rdn(rdn: &str) -> Option<String> {
    let (_, raw) = rdn.split_once('=')?;
    let mut out = Vec::new();
    let mut bytes = raw.bytes();
    while let Some(b) = bytes.next() {
        if b != b'\\' {
            out.push(b);
            continue;
        }
        let first = bytes.next()?;
        if first.is_ascii_hexdigit() {
            let pair = [first, bytes.next()?];
            out.push(u8::from_str_radix(std::str::from_utf8(&pair).ok()?, 16).ok()?);
        } else {
            out.push(first);
        }
    }
    String::from_utf8(out).ok()
}
/// Le serveur rend toujours la même forme échappée, quelle que soit la saisie.
fn echapper(valeur: &str) -> String {
    let mut out = String::new();
    for (i, c) in valeur.char_indices() {
        if matches!(c, ',' | '+' | '"' | '\\' | '<' | '>' | ';' | '=')
            || i == 0 && matches!(c, '#' | ' ')
            || i + 1 == valeur.len() && c == ' ' && i > 0
        {
            out.push('\\');
        }
        out.push(c);
    }
    out
}
/// Clé de comparaison d’un DN, insensible à la casse et aux échappements.
pub(crate) fn cle(dn: &str) -> Option<String> {
    let mut out = String::new();
    let mut reste = Some(dn);
    while let Some(part) = reste {
        let (rdn, next) = couper(part);
        let (genre, _) = rdn.split_once('=')?;
        out.push_str(&genre.to_lowercase());
        out.push('\u{1}');
        out.push_str(&valeur_rdn(rdn)?.to_lowercase());
        out.push('\u{2}');
        reste = next;
    }
    Some(out)
}

#[derive(Clone)]
pub(crate) struct Fiche {
    pub(crate) guid: Guid,
    pub(crate) parent: Option<Guid>,
    /// « CN » ou « OU », puis le nom sans échappement.
    genre: String,
    nom: String,
    pub(crate) classe: String,
    valeurs: BTreeMap<String, Vec<Vec<u8>>>,
    liens: BTreeMap<String, Vec<Guid>>,
    pub(crate) regles: Vec<Regle>,
    pub(crate) isolee: bool,
    pub(crate) proprietaire: Sid,
    cree: OffsetDateTime,
    modifie: OffsetDateTime,
    usn_cree: u64,
    usn: u64,
}

type Geste = Box<dyn FnOnce(&mut Annuaire)>;
/// Ce qui arrive à la prochaine écriture reçue.
pub(crate) enum Panne {
    /// Le serveur refuse. Rien n’est écrit.
    Refus(u32),
    /// L’écriture est faite mais sa réponse se perd.
    ReponsePerdue(u32),
    /// Un autre administrateur intervient juste avant l’écriture.
    Avant(Geste),
    /// Il intervient juste après, avant la relecture de contrôle.
    Apres(Geste),
}

#[derive(Clone)]
pub(crate) struct Controleur {
    pub(crate) nom: String,
    pub(crate) joignable: bool,
    pub(crate) synchronise: bool,
    pub(crate) catalogue: bool,
    pub(crate) services: Vec<(String, String)>,
    pub(crate) voisins: Option<Vec<Value>>,
    /// Journal Sécurité. `None` : ce compte n’a pas le droit de le lire.
    pub(crate) journal: Option<Vec<Audit>>,
    /// Modifications de comptes et de groupes auditées par ce contrôleur seul.
    pub(crate) gestes: Vec<Trace>,
    /// Premier événement encore gardé. `None` : début du journal illisible.
    pub(crate) debut: Option<OffsetDateTime>,
}
/// Champs d’un événement 4720 à 4781, sous leurs noms Windows.
#[derive(Clone)]
pub(crate) struct Trace {
    pub(crate) id: u64,
    pub(crate) date: OffsetDateTime,
    pub(crate) champs: Vec<(&'static str, String)>,
}
/// Verrouillage 4740, ou échec Kerberos 4771 quand `echec` est vrai.
#[derive(Clone)]
pub(crate) struct Audit {
    pub(crate) echec: bool,
    pub(crate) sid: Sid,
    pub(crate) date: OffsetDateTime,
    pub(crate) poste: String,
}

pub(crate) struct Annuaire {
    pub(crate) racine: String,
    pub(crate) domaine: String,
    fiches: Vec<Fiche>,
    /// Objets supprimés, avec les groupes qui les contenaient. Hors de `fiches`,
    /// aucune lecture ordinaire ne les atteint.
    jetes: Vec<(Fiche, Vec<Guid>)>,
    /// Le compte ne peut pas lister la corbeille.
    pub(crate) corbeille_fermee: bool,
    usn: u64,
    rid: u32,
    /// Compte Windows de la session, puis identité empruntée éventuelle.
    pub(crate) session: String,
    pub(crate) emprunt: Option<String>,
    pub(crate) controleurs: Vec<Controleur>,
    pub(crate) actif: usize,
    pub(crate) pdc: Option<String>,
    pub(crate) canal_clair: bool,
    /// Choix du banc, RFC 4511 §4.10 : comparer un attribut absent rend 16.
    pub(crate) comparaison_absente: u32,
    pub(crate) pannes: VecDeque<Panne>,
    /// Interventions concurrentes placées avant la énième recherche reçue.
    pub(crate) reveils: Vec<(u64, Geste)>,
    pub(crate) recherches: u64,
    pub(crate) ecritures: Vec<Value>,
}

thread_local! { static BANC: RefCell<Option<Annuaire>> = const { RefCell::new(None) }; }
pub(crate) fn installer(annuaire: Annuaire) {
    BANC.with_borrow_mut(|b| *b = Some(annuaire));
}
pub(crate) fn present() -> bool {
    BANC.with_borrow(Option::is_some)
}
pub(crate) fn avec<T>(run: impl FnOnce(&mut Annuaire) -> T) -> T {
    BANC.with_borrow_mut(|b| run(b.as_mut().expect("annuaire fictif installé")))
}

fn horodatage(t: OffsetDateTime) -> String {
    format!(
        "{:04}{:02}{:02}{:02}{:02}{:02}.0Z",
        t.year(),
        t.month() as u8,
        t.day(),
        t.hour(),
        t.minute(),
        t.second()
    )
}
/// Date Windows, centaines de nanosecondes depuis 1601.
pub(crate) fn filetime(t: OffsetDateTime) -> i64 {
    (t.unix_timestamp() + 11_644_473_600) * 10_000_000
}

struct Vue<'a> {
    annuaire: &'a Annuaire,
    fiche: &'a Fiche,
    regles: Vec<Regle>,
    jetons: &'a [Sid],
    descripteur: u8,
}
impl Vue<'_> {
    fn autorise(&self, droit: u32, cibles: &[Guid]) -> bool {
        droits::accorde(
            &self.regles,
            self.jetons,
            self.fiche.sid().as_ref(),
            droit,
            cibles,
        )
    }
}
impl Lecture for Vue<'_> {
    fn valeurs(&self, nom: &str) -> Option<Vec<Vec<u8>>> {
        if nom.eq_ignore_ascii_case("nTSecurityDescriptor") {
            return (self.descripteur != 0 && self.autorise(droits::LIRE_DROITS, &[])).then(|| {
                vec![droits::descripteur(
                    &self.fiche.proprietaire,
                    &self.regles,
                    self.fiche.isolee,
                    self.descripteur,
                )]
            });
        }
        if !self.autorise(droits::LIRE, &cibles(nom)) {
            return None;
        }
        self.annuaire
            .calculer(self, nom)
            .or_else(|| self.annuaire.enregistre(self.fiche, nom))
    }
    fn syntaxe(&self, nom: &str) -> Syntaxe {
        attribut(nom).map_or(Texte, |a| a.syntaxe)
    }
    fn categorie(&self, nom: &str) -> Option<String> {
        nom_categorie(nom).map(|c| self.annuaire.schema_dn(c))
    }
    fn chaine(&self, nom: &str, dn: &str) -> bool {
        let Some(but) = self.annuaire.trouver(dn) else {
            return false;
        };
        let mut vus = vec![self.fiche.guid];
        let mut i = 0;
        while i < vus.len() {
            for next in self.annuaire.suivants(vus[i], nom) {
                if next == but {
                    return true;
                }
                if !vus.contains(&next) {
                    vus.push(next);
                }
            }
            i += 1;
        }
        false
    }
}

impl Fiche {
    fn texte(&self, nom: &str) -> Option<String> {
        self.valeurs
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(nom))
            .and_then(|(_, v)| v.first())
            .and_then(|v| String::from_utf8(v.clone()).ok())
    }
    fn nombre(&self, nom: &str) -> i64 {
        self.texte(nom).and_then(|s| s.parse().ok()).unwrap_or(0)
    }
    pub(crate) fn sid(&self) -> Option<Sid> {
        self.valeurs
            .get("objectSid")
            .and_then(|v| v.first().cloned())
    }
    fn lettre(&self) -> &'static str {
        match self.classe.as_str() {
            "user" => "u",
            "computer" => "c",
            "group" => "g",
            "organizationalUnit" => "o",
            _ => "-",
        }
    }
}

impl Annuaire {
    pub(crate) fn nouveau(domaine: &str, session: &str) -> Self {
        let racine = domaine
            .split('.')
            .map(|p| format!("DC={p}"))
            .collect::<Vec<_>>()
            .join(",");
        Self {
            racine,
            domaine: domaine.into(),
            fiches: vec![],
            jetes: vec![],
            corbeille_fermee: false,
            usn: 41_000,
            rid: 1500,
            session: session.into(),
            emprunt: None,
            controleurs: vec![],
            actif: 0,
            pdc: None,
            canal_clair: false,
            comparaison_absente: 16,
            pannes: VecDeque::new(),
            reveils: vec![],
            recherches: 0,
            ecritures: vec![],
        }
    }
    fn configuration(&self) -> String {
        format!("CN=Configuration,{}", self.racine)
    }
    fn schema_dn(&self, nom: &str) -> String {
        format!("CN={nom},CN=Schema,{}", self.configuration())
    }

    // Lecture directe, sans droits. Sert aux constats indépendants.
    fn rang(&self, id: Guid) -> Option<usize> {
        self.fiches.iter().position(|f| f.guid == id)
    }
    pub(crate) fn fiche(&self, id: Guid) -> Option<&Fiche> {
        self.rang(id)
            .map(|i| &self.fiches[i])
            .or_else(|| self.jetes.iter().map(|(f, _)| f).find(|f| f.guid == id))
    }
    pub(crate) fn dn(&self, id: Guid) -> Option<String> {
        let f = self.fiche(id)?;
        match f.parent {
            None => Some(f.nom.clone()),
            Some(parent) => Some(format!(
                "{}={},{}",
                f.genre,
                echapper(&f.nom),
                self.dn(parent)?
            )),
        }
    }
    pub(crate) fn trouver(&self, dn: &str) -> Option<Guid> {
        if let Some(raw) = dn.strip_prefix("<GUID=").and_then(|s| s.strip_suffix('>')) {
            return guid(raw).filter(|id| self.rang(*id).is_some());
        }
        let voulu = cle(dn)?;
        self.fiches
            .iter()
            .find(|f| self.dn(f.guid).and_then(|s| cle(&s)).as_deref() == Some(&voulu))
            .map(|f| f.guid)
    }
    pub(crate) fn compte(&self, nom: &str) -> Option<Guid> {
        self.fiches
            .iter()
            .find(|f| {
                f.texte("sAMAccountName")
                    .is_some_and(|s| s.eq_ignore_ascii_case(nom))
            })
            .map(|f| f.guid)
    }
    /// Valeurs lisibles par un constat extérieur, triées.
    pub(crate) fn constat(&self, dn: &str, nom: &str) -> Vec<String> {
        let Some(id) = self.trouver(dn) else {
            return vec![];
        };
        let f = self.fiche(id).expect("fiche");
        let vue = Vue {
            annuaire: self,
            fiche: f,
            regles: vec![Regle::permet(droits::tout_le_monde(), droits::TOUT)],
            jetons: &[droits::tout_le_monde()],
            descripteur: 0,
        };
        let mut out: Vec<String> = vue
            .valeurs(nom)
            .unwrap_or_default()
            .iter()
            .map(|v| match String::from_utf8(v.clone()) {
                Ok(s) if !s.chars().any(char::is_control) => s,
                _ => v.iter().map(|b| format!("{b:02x}")).collect(),
            })
            .collect();
        out.sort();
        out
    }
    /// Empreinte complète, pour prouver qu’aucune propriété n’a bougé.
    pub(crate) fn photographie(&self) -> Value {
        let mut rows = serde_json::Map::new();
        for f in &self.fiches {
            let mut entry = serde_json::Map::new();
            for (k, v) in &f.valeurs {
                entry.insert(k.clone(), json!(v));
            }
            for (k, v) in &f.liens {
                let mut names: Vec<_> = v.iter().filter_map(|id| self.dn(*id)).collect();
                names.sort();
                entry.insert(k.clone(), json!(names));
            }
            entry.insert("usn".into(), json!(f.usn));
            entry.insert("guid".into(), json!(f.guid));
            entry.insert("regles".into(), json!(format!("{:?}", f.regles)));
            rows.insert(self.dn(f.guid).unwrap_or_default(), entry.into());
        }
        rows.into()
    }
    pub(crate) fn enfants(&self, id: Guid) -> Vec<Guid> {
        self.fiches
            .iter()
            .filter(|f| f.parent == Some(id))
            .map(|f| f.guid)
            .collect()
    }
    fn descendants(&self, id: Guid) -> Vec<Guid> {
        let mut out = vec![id];
        let mut i = 0;
        while i < out.len() {
            out.extend(self.enfants(out[i]));
            i += 1;
        }
        out
    }
    fn suivants(&self, id: Guid, nom: &str) -> Vec<Guid> {
        let directe = |lien: &str| {
            self.fiche(id)
                .and_then(|f| f.liens.get(lien).cloned())
                .unwrap_or_default()
        };
        let inverse = |lien: &str| {
            self.fiches
                .iter()
                .filter(|f| f.liens.get(lien).is_some_and(|v| v.contains(&id)))
                .map(|f| f.guid)
                .collect()
        };
        match nom.to_ascii_lowercase().as_str() {
            "member" => directe("member"),
            "manager" => directe("manager"),
            "managedby" => directe("managedBy"),
            "memberof" => inverse("member"),
            "directreports" => inverse("manager"),
            "managedobjects" => inverse("managedBy"),
            _ => vec![],
        }
    }
    fn principal(&self, f: &Fiche) -> Option<Guid> {
        let rid = f.nombre("primaryGroupID") as u32;
        self.fiches
            .iter()
            .find(|g| g.classe == "group" && g.sid() == Some(droits::du_domaine(rid)))
            .map(|g| g.guid)
    }
    /// Groupes directs, imbriqués et principal d’une identité.
    fn groupes(&self, id: Guid) -> Vec<Sid> {
        let Some(f) = self.fiche(id) else {
            return vec![];
        };
        let mut ids: Vec<Guid> = self.principal(f).into_iter().collect();
        ids.extend(self.suivants(id, "memberOf"));
        let mut i = 0;
        while i < ids.len() {
            for next in self.suivants(ids[i], "memberOf") {
                if !ids.contains(&next) {
                    ids.push(next);
                }
            }
            i += 1;
        }
        ids.iter()
            .filter_map(|id| self.fiche(*id))
            .filter(|g| g.nombre("groupType") < 0)
            .filter_map(Fiche::sid)
            .collect()
    }
    fn jetons(&self, compte: &str) -> Vec<Sid> {
        let court = compte.rsplit_once('\\').map_or(compte, |(_, n)| n);
        let court = court.split_once('@').map_or(court, |(n, _)| n);
        let mut out = vec![droits::tout_le_monde(), droits::authentifies()];
        if let Some(id) = self.compte(court) {
            out.extend(self.fiche(id).and_then(Fiche::sid));
            out.extend(self.groupes(id));
        }
        out
    }
    pub(crate) fn identite(&self) -> Option<String> {
        let nom = self.emprunt.as_ref().unwrap_or(&self.session);
        let court = nom.rsplit_once('\\').map_or(nom.as_str(), |(_, n)| n);
        let court = court.split_once('@').map_or(court, |(n, _)| n);
        self.compte(court).map(|_| nom.clone())
    }
    pub(crate) fn joignable(&self, hote: &str) -> bool {
        self.controleur(hote).is_some_and(|c| c.joignable)
    }
    fn controleur(&self, hote: &str) -> Option<&Controleur> {
        if hote.eq_ignore_ascii_case(&self.domaine) {
            self.controleurs.get(self.actif)
        } else {
            self.controleurs
                .iter()
                .find(|c| c.nom.eq_ignore_ascii_case(hote))
        }
    }
    fn regles(&self, f: &Fiche) -> Vec<Regle> {
        let mut parents = Vec::new();
        let mut isolee = f.isolee;
        let mut at = f.parent;
        while let (Some(id), false) = (at, isolee) {
            let p = self.fiche(id).expect("parent");
            parents.push(p.regles.as_slice());
            isolee = p.isolee;
            at = p.parent;
        }
        droits::effectives(&f.regles, parents.into_iter(), schema(&f.classe))
    }
    fn vue<'a>(&'a self, id: Guid, jetons: &'a [Sid], descripteur: u8) -> Option<Vue<'a>> {
        let fiche = self.fiche(id)?;
        Some(Vue {
            annuaire: self,
            fiche,
            regles: self.regles(fiche),
            jetons,
            descripteur,
        })
    }
    /// Un objet n’apparaît que si son contenant peut être listé.
    fn visible(&self, id: Guid, jetons: &[Sid]) -> bool {
        self.vue(id, jetons, 0).is_some_and(|v| {
            v.autorise(droits::VOIR, &[])
                || v.fiche.parent.is_none_or(|p| {
                    self.vue(p, jetons, 0)
                        .is_some_and(|p| p.autorise(droits::LISTER, &[]))
                })
        })
    }

    fn enregistre(&self, f: &Fiche, nom: &str) -> Option<Vec<Vec<u8>>> {
        let ids = self.suivants(f.guid, nom);
        if !ids.is_empty() {
            return Some(
                ids.iter()
                    .filter_map(|id| self.dn(*id))
                    .map(String::into_bytes)
                    .collect(),
            );
        }
        f.valeurs
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(nom))
            .map(|(_, v)| v.clone())
            .filter(|v| !v.is_empty())
    }
    fn calculer(&self, vue: &Vue<'_>, nom: &str) -> Option<Vec<Vec<u8>>> {
        let f = vue.fiche;
        let texte = |s: String| Some(vec![s.into_bytes()]);
        let liste = |v: Vec<&str>| {
            (!v.is_empty()).then(|| v.iter().map(|s| s.as_bytes().to_vec()).collect())
        };
        let utilisateur = matches!(f.classe.as_str(), "user" | "computer");
        match nom.to_ascii_lowercase().as_str() {
            "objectguid" => Some(vec![f.guid.to_vec()]),
            "distinguishedname" => texte(self.dn(f.guid)?),
            // Le lien suit l’ancienne unité, même supprimée à son tour.
            "lastknownparent" => {
                texte(self.dn(f.valeurs.get("lastKnownParent")?.first()?.as_slice().try_into().ok()?)?)
            }
            "name" => texte(f.nom.clone()),
            "cn" if f.genre == "CN" => texte(f.nom.clone()),
            "ou" if f.genre == "OU" => texte(f.nom.clone()),
            "objectclass" => liste(lignee(&f.classe).to_vec()),
            "objectcategory" => texte(self.schema_dn(nom_categorie(&f.classe)?)),
            "whencreated" => texte(horodatage(f.cree)),
            "whenchanged" => texte(horodatage(f.modifie)),
            "usncreated" => texte(f.usn_cree.to_string()),
            "usnchanged" => texte(f.usn.to_string()),
            "tokengroups" => {
                let sids = self.groupes(f.guid);
                (!sids.is_empty()).then_some(sids)
            }
            "allowedattributeseffective" => liste(
                ATTRIBUTS
                    .iter()
                    .filter(|a| a.classes.contains(f.lettre()))
                    .filter(|a| vue.autorise(droits::ECRIRE, &cibles(a.nom)))
                    .map(|a| a.nom)
                    .collect(),
            ),
            "allowedchildclasseseffective" => liste(
                ["user", "computer", "group", "organizationalUnit"]
                    .into_iter()
                    .filter(|c| vue.autorise(droits::CREER, &[schema(c)]))
                    .collect(),
            ),
            "msds-user-account-control-computed" if utilisateur => {
                let mut flags = 0;
                if f.nombre("lockoutTime") != 0 {
                    flags |= 0x10;
                }
                let limite = self.echeance(f);
                if limite == 0 || limite < filetime(crate::clock::utc()) {
                    flags |= 0x80_0000;
                }
                texte(flags.to_string())
            }
            "msds-userpasswordexpirytimecomputed" if utilisateur => {
                texte(self.echeance(f).to_string())
            }
            _ => None,
        }
    }
    fn echeance(&self, f: &Fiche) -> i64 {
        let pose = f.nombre("pwdLastSet");
        if f.nombre("userAccountControl") & 0x1_0000 != 0 {
            i64::MAX
        } else if pose == 0 {
            0
        } else {
            pose + 90 * 864_000_000_000
        }
    }

    fn racine_dse(&self, hote: &str, jetons: &[Sid], clefs: &[String]) -> Result<Vec<Ligne>, u32> {
        let dc = self.controleur(hote).ok_or(81u32)?;
        let court = dc.nom.split('.').next().unwrap_or_default();
        let config = self.configuration();
        let booleen = |b: bool| if b { "TRUE" } else { "FALSE" }.as_bytes().to_vec();
        let mut row = Vec::new();
        for clef in clefs {
            let values = match clef.to_ascii_lowercase().as_str() {
                "dsservicename" => vec![format!(
                    "CN=NTDS Settings,CN={court},CN=Servers,CN=Demo,CN=Sites,{config}"
                )
                .into_bytes()],
                "defaultnamingcontext" | "rootdomainnamingcontext" => {
                    vec![self.racine.clone().into_bytes()]
                }
                "configurationnamingcontext" => vec![config.clone().into_bytes()],
                "schemanamingcontext" => vec![format!("CN=Schema,{config}").into_bytes()],
                "domainfunctionality" => vec![b"7".to_vec()],
                "dnshostname" => vec![dc.nom.clone().into_bytes()],
                "issynchronized" => vec![booleen(dc.synchronise)],
                "isglobalcatalogready" => vec![booleen(dc.catalogue)],
                "currenttime" => vec![horodatage(crate::clock::utc()).into_bytes()],
                "tokengroups" => jetons.to_vec(),
                _ => continue,
            };
            row.push((clef.clone(), values));
        }
        Ok(vec![row])
    }

    pub(crate) fn chercher(&mut self, d: &Demande<'_>) -> Result<Vec<Ligne>, u32> {
        self.recherches += 1;
        // Ce qui ne doit jamais partir sur le réseau, quel que soit l’écran.
        for clef in d.clefs {
            let clef = clef.to_lowercase();
            assert!(!["ms-mcs-admpwd", "msfve-keypackage"].contains(&clef.as_str()), "secret demandé : {clef}");
            assert!(clef != "msfve-recoverypassword" || d.portee == Portee::Base, "clé demandée dans une liste");
        }
        let (dus, reste) = std::mem::take(&mut self.reveils)
            .into_iter()
            .partition(|(n, _)| *n <= self.recherches);
        self.reveils = reste;
        for (_, geste) in Vec::<(u64, Geste)>::from(dus) {
            geste(self);
        }
        let jetons = self.jetons(d.operateur);
        if d.base.is_empty() {
            if d.portee != Portee::Base {
                return Err(32);
            }
            return self.racine_dse(d.hote, &jetons, d.clefs);
        }
        if d.supprimes {
            return self.chercher_supprimes(d, &jetons);
        }
        let base = self
            .trouver(d.base)
            .filter(|id| self.visible(*id, &jetons))
            .ok_or(32u32)?;
        let filtre = filtre::lire(d.filtre).ok_or(87u32)?;
        let ids = match d.portee {
            Portee::Base => vec![base],
            Portee::Enfants => self.enfants(base),
            Portee::Branche => self.descendants(base),
        };
        let mut rows = Vec::new();
        for id in ids {
            if !self.visible(id, &jetons) {
                continue;
            }
            let vue = self.vue(id, &jetons, d.descripteur).ok_or(32u32)?;
            if filtre.vrai(&vue) {
                rows.push(Self::projeter(&vue, d.clefs, d.portee == Portee::Base));
            }
        }
        Ok(rows)
    }
    fn chercher_supprimes(&self, d: &Demande<'_>, jetons: &[Sid]) -> Result<Vec<Ligne>, u32> {
        let seul = d.base.strip_prefix("<GUID=").and_then(|s| guid(s.strip_suffix('>')?));
        let bac = format!("CN=Deleted Objects,{}", self.racine);
        match d.portee {
            _ if self.corbeille_fermee => return Err(32),
            Portee::Base if seul.is_some() => (),
            Portee::Enfants if d.base == bac => (),
            _ => return Err(32),
        }
        let filtre = filtre::lire(d.filtre).ok_or(87u32)?;
        let mut rows = Vec::new();
        for (f, _) in self.jetes.iter().filter(|(f, _)| seul.is_none_or(|id| id == f.guid)) {
            let vue = self.vue(f.guid, jetons, 0).ok_or(32u32)?;
            if filtre.vrai(&vue) {
                rows.push(Self::projeter(&vue, d.clefs, seul.is_some()));
            }
        }
        Ok(rows)
    }
    fn projeter(vue: &Vue<'_>, clefs: &[String], base: bool) -> Ligne {
        let mut row = Vec::new();
        for clef in clefs {
            let (nom, tranche) = match clef.split_once(";range=") {
                Some((nom, range)) => (nom, Some(range)),
                None => (clef.as_str(), None),
            };
            // Attribut construit réservé à une lecture de portée BASE.
            if nom.eq_ignore_ascii_case("tokenGroups") && !base {
                continue;
            }
            let Some(values) = vue.valeurs(nom) else {
                continue;
            };
            let affiche = attribut(nom).map_or(nom, |a| a.nom);
            // MaxValRange. Au-delà, le serveur rend le nom nu sans valeur et
            // une première tranche.
            const PAGE: usize = 1500;
            let (debut, fin) = match tranche {
                None if values.len() <= PAGE => {
                    row.push((affiche.to_owned(), values));
                    continue;
                }
                None => {
                    row.push((affiche.to_owned(), vec![]));
                    (0, PAGE)
                }
                Some(range) => {
                    let (a, b) = range.split_once('-').unwrap_or(("0", "*"));
                    let debut: usize = a.parse().unwrap_or(0);
                    let fin = b.parse::<usize>().map_or(usize::MAX, |n| n + 1);
                    (debut, fin.min(debut + PAGE))
                }
            };
            if debut >= values.len() {
                continue;
            }
            let fin = fin.min(values.len());
            let titre = if fin == values.len() {
                format!("{affiche};range={debut}-*")
            } else {
                format!("{affiche};range={debut}-{}", fin - 1)
            };
            row.push((titre, values[debut..fin].to_vec()));
        }
        row
    }
    pub(crate) fn comparer(&mut self, operateur: &str, dn: &str, nom: &str, valeur: &str) -> u32 {
        self.recherches += 1;
        let jetons = self.jetons(operateur);
        let Some(vue) = self
            .trouver(dn)
            .filter(|id| self.visible(*id, &jetons))
            .and_then(|id| self.vue(id, &jetons, 0))
        else {
            return 32;
        };
        match vue.valeurs(nom) {
            None => self.comparaison_absente,
            Some(rows) => {
                let voulu = cle(valeur);
                if rows
                    .iter()
                    .any(|v| cle(&String::from_utf8_lossy(v)) == voulu)
                {
                    6
                } else {
                    5
                }
            }
        }
    }

    // Écritures reçues par le protocole, avec droits, pannes et journal.
    fn recevoir(
        &mut self,
        operateur: &str,
        genre: &str,
        cible: &str,
        detail: Value,
        ecrire: impl FnOnce(&mut Self, &[Sid]) -> u32,
    ) -> u32 {
        let mut panne = self.pannes.pop_front();
        if let Some(Panne::Avant(geste)) = panne {
            geste(self);
            panne = None;
        }
        let jetons = self.jetons(operateur);
        let code = match &panne {
            Some(Panne::Refus(code)) => *code,
            _ => ecrire(self, &jetons),
        };
        self.ecritures.push(
            json!({"operateur":operateur,"genre":genre,"cible":cible,"detail":detail,"code":code}),
        );
        match panne {
            Some(Panne::ReponsePerdue(perdu)) if code == 0 => perdu,
            Some(Panne::Apres(geste)) => {
                geste(self);
                code
            }
            _ => code,
        }
    }
    fn toucher(&mut self, id: Guid) {
        self.usn += 1;
        let usn = self.usn;
        if let Some(i) = self.rang(id) {
            self.fiches[i].usn = usn;
            self.fiches[i].modifie = crate::clock::utc();
        }
    }

    pub(crate) fn modifier(&mut self, operateur: &str, dn: &str, mods: &[Modification]) -> u32 {
        let detail = mods
            .iter()
            .map(|m| {
                let geste = ["ajout", "retrait", "remplacement"][m.operation as usize];
                let valeurs: Vec<_> = m.valeurs.iter().map(|v| String::from_utf8_lossy(v)).collect();
                json!({"operation":geste,"attribut":m.attribut,"valeurs":valeurs})
            })
            .collect();
        self.recevoir(operateur, "modification", dn, detail, |a, jetons| {
            let Some(id) = a.trouver(dn) else {
                return 32;
            };
            {
                let vue = a.vue(id, jetons, 0).expect("fiche");
                if mods
                    .iter()
                    .any(|m| !vue.autorise(droits::ECRIRE, &cibles(&m.attribut)))
                {
                    return 50;
                }
            }
            match a.appliquer(id, mods) {
                Ok(()) => 0,
                Err(code) => code,
            }
        })
    }
    fn appliquer(&mut self, id: Guid, mods: &[Modification]) -> Result<(), u32> {
        let i = self.rang(id).ok_or(32u32)?;
        let mut valeurs = self.fiches[i].valeurs.clone();
        let mut liens = self.fiches[i].liens.clone();
        for m in mods {
            let spec = attribut(&m.attribut)
                .filter(|s| s.classes.contains(self.fiches[i].lettre()))
                .ok_or(if attribut(&m.attribut).is_some() { 65u32 } else { 16 })?;
            if spec.unique && m.valeurs.len() > 1 {
                return Err(19);
            }
            if spec.syntaxe == Lien {
                let mut voulus = Vec::new();
                for v in &m.valeurs {
                    voulus.push(
                        self.trouver(&String::from_utf8_lossy(v))
                            .ok_or(if m.operation == 1 { 16u32 } else { 19 })?,
                    );
                }
                let rows = liens.entry(spec.nom.into()).or_default();
                for v in &voulus {
                    let deja = rows.contains(v);
                    match m.operation {
                        // Choix du banc : 68 pour un membre déjà présent, 53
                        // pour le retrait d’un membre absent.
                        0 if deja || spec.unique && !rows.is_empty() => {
                            return Err(if spec.unique { 20 } else { 68 })
                        }
                        0 => rows.push(*v),
                        1 if !deja => return Err(if spec.unique { 16 } else { 53 }),
                        1 => rows.retain(|r| r != v),
                        _ => (),
                    }
                }
                match m.operation {
                    1 if voulus.is_empty() && rows.is_empty() => return Err(16),
                    1 if voulus.is_empty() => rows.clear(),
                    2 => *rows = voulus,
                    _ => (),
                }
                continue;
            }
            // Une valeur retirée n’est pas une valeur écrite.
            for v in m.valeurs.iter().filter(|_| m.operation != 1) {
                self.contraindre(spec, v)?;
            }
            let rows = valeurs.entry(spec.nom.into()).or_default();
            match m.operation {
                0 => {
                    if spec.unique && !rows.is_empty() {
                        // Choix du banc : une valeur déjà présente, même
                        // illisible pour le demandeur, bloque l’ajout.
                        return Err(20);
                    }
                    for v in &m.valeurs {
                        if rows.contains(v) {
                            return Err(20);
                        }
                        rows.push(v.clone());
                    }
                }
                1 if m.valeurs.is_empty() => {
                    if rows.is_empty() {
                        return Err(16);
                    }
                    rows.clear();
                }
                1 => {
                    for v in &m.valeurs {
                        let at = rows.iter().position(|r| r == v).ok_or(16u32)?;
                        rows.remove(at);
                    }
                }
                _ => *rows = m.valeurs.clone(),
            }
        }
        valeurs.retain(|_, v| !v.is_empty());
        liens.retain(|_, v| !v.is_empty());
        self.fiches[i].valeurs = valeurs;
        self.fiches[i].liens = liens;
        self.toucher(id);
        Ok(())
    }
    fn contraindre(&self, spec: &Attribut, valeur: &[u8]) -> Result<(), u32> {
        let texte = String::from_utf8_lossy(valeur);
        match spec.nom {
            "userAccountControl" => {
                texte.parse::<u32>().map_err(|_| 21u32)?;
            }
            // Un client ne peut qu’exiger un changement ou dater de maintenant.
            "pwdLastSet" if !matches!(texte.as_ref(), "0" | "-1") => return Err(53),
            "lockoutTime" if texte != "0" => return Err(53),
            "accountExpires" => {
                texte.parse::<i64>().map_err(|_| 21u32)?;
            }
            _ => (),
        }
        let definition = self.trouver(&self.schema_dn(spec.nom));
        if let Some(d) = definition.and_then(|id| self.fiche(id)) {
            let longueur = texte.encode_utf16().count() as i64;
            let borne = |nom| d.texte(nom).and_then(|s| s.parse::<i64>().ok());
            if borne("rangeUpper").is_some_and(|max| longueur > max)
                || borne("rangeLower").is_some_and(|min| longueur < min)
            {
                return Err(19);
            }
        }
        Ok(())
    }

    pub(crate) fn ajouter(&mut self, operateur: &str, dn: &str, attrs: &[Modification]) -> u32 {
        let detail = attrs
            .iter()
            .map(|m| {
                let premiere = m.valeurs.first().map_or(&[][..], Vec::as_slice);
                (m.attribut.clone(), json!(String::from_utf8_lossy(premiere)))
            })
            .collect::<serde_json::Map<_, _>>()
            .into();
        let proprietaire = operateur.to_owned();
        self.recevoir(operateur, "création", dn, detail, |a, jetons| {
            let get = |nom: &str| {
                attrs
                    .iter()
                    .find(|m| m.attribut.eq_ignore_ascii_case(nom))
                    .and_then(|m| m.valeurs.last())
                    .map(|v| String::from_utf8_lossy(v).into_owned())
            };
            let (rdn, Some(parent)) = couper(dn) else {
                return 34;
            };
            let (Some(classe), Some(nom)) = (get("objectClass"), valeur_rdn(rdn)) else {
                return 65;
            };
            let Some(parent) = a.trouver(parent) else {
                return 32;
            };
            if !a
                .vue(parent, jetons, 0)
                .expect("parent")
                .autorise(droits::CREER, &[schema(&classe)])
            {
                return 50;
            }
            if a.trouver(dn).is_some()
                || get("sAMAccountName").is_some_and(|s| a.compte(&s).is_some())
            {
                return 68;
            }
            let genre = rdn.split_once('=').map_or("CN", |p| p.0).to_uppercase();
            let id = a.creer(parent, &genre, &nom, &classe);
            let i = a.rang(id).expect("fiche créée");
            if matches!(classe.as_str(), "group" | "user") {
                a.rid += 1;
                let sid = droits::du_domaine(a.rid);
                a.fiches[i].valeurs.insert("objectSid".into(), vec![sid]);
            }
            if classe == "user" {
                // Ce que l’annuaire pose seul. 546 : mot de passe facultatif quand rien n’est demandé.
                for (nom, valeur) in [("primaryGroupID", "513"), ("pwdLastSet", "0"), ("userAccountControl", "546")] {
                    a.fiches[i].valeurs.insert(nom.into(), vec![valeur.into()]);
                }
            }
            for m in attrs {
                let Some(spec) = attribut(&m.attribut) else {
                    a.fiches.remove(i);
                    return 16;
                };
                if !matches!(spec.nom, "objectClass" | "cn" | "ou" | "name") {
                    a.fiches[i]
                        .valeurs
                        .insert(spec.nom.into(), m.valeurs.clone());
                }
            }
            let owner = a.jetons(&proprietaire).into_iter().nth(2);
            a.fiches[i].proprietaire = owner.unwrap_or_else(droits::administrateurs);
            0
        })
    }
    pub(crate) fn supprimer(&mut self, operateur: &str, dn: &str) -> u32 {
        self.recevoir(operateur, "suppression", dn, Value::Null, |a, jetons| {
            let Some(id) = a.trouver(dn) else {
                return 32;
            };
            let f = a.fiche(id).expect("fiche");
            let direct = a
                .vue(id, jetons, 0)
                .expect("fiche")
                .autorise(droits::SUPPRIMER, &[]);
            let par_parent = f.parent.and_then(|p| a.vue(p, jetons, 0)).is_some_and(|p| {
                p.autorise(droits::SUPPRIMER_ENFANT, &[schema(&f.classe)])
            });
            if !direct && !par_parent {
                return 50;
            }
            if f.nombre("systemFlags") < 0 {
                return 53;
            }
            // Choix du banc : 66, l’objet contient encore d’autres objets.
            if !a.enfants(id).is_empty() {
                return 66;
            }
            a.jeter(id);
            0
        })
    }
    /// Suppression ordinaire. Corbeille éteinte, il ne reste rien d’utilisable.
    pub(crate) fn jeter(&mut self, id: Guid) {
        let mut f = self.fiche(id).expect("fiche").clone();
        let groupes = self.suivants(id, "memberOf");
        let regles = self.regles(&f);
        self.effacer(id);
        if !self.corbeille() {
            return;
        }
        let parent = f.parent.take().expect("parent");
        for (cle, valeur) in [
            ("isDeleted", b"TRUE".to_vec()),
            ("lastKnownParent", parent.to_vec()),
            ("msDS-LastKnownRDN", f.nom.clone().into_bytes()),
        ] {
            f.valeurs.insert(cle.into(), vec![valeur]);
        }
        let marque: String = f.guid.iter().map(|b| format!("{b:02x}")).collect();
        f.nom = format!("{}={}\\0ADEL:{marque},CN=Deleted Objects,{}", f.genre, echapper(&f.nom), self.racine);
        (f.regles, f.isolee, f.modifie, f.usn) = (regles, true, crate::clock::utc(), self.usn);
        self.jetes.push((f, groupes));
    }
    pub(crate) fn corbeille(&self) -> bool {
        let dn = format!("CN=Recycle Bin Feature,CN=Optional Features,CN=Directory Service,CN=Windows NT,CN=Services,{}", self.configuration());
        self.trouver(&dn).and_then(|id| self.fiche(id)).is_some_and(|f| f.valeurs.contains_key("msDS-EnabledFeatureBL"))
    }
    /// Réanimation : isDeleted retiré et nouveau chemin posé dans la même demande.
    pub(crate) fn restaurer(&mut self, operateur: &str, cible: &str, mods: &[Modification]) -> u32 {
        let formes: Vec<_> = mods.iter().map(|m| (m.operation, m.attribut.as_str(), m.valeurs.len())).collect();
        assert_eq!(formes, [(1, "isDeleted", 0), (2, "distinguishedName", 1)]);
        let dn = String::from_utf8(mods[1].valeurs[0].clone()).expect("chemin");
        self.recevoir(operateur, "restauration", cible, json!({"dn":dn}), |a, jetons| {
            let id = cible.strip_prefix("<GUID=").and_then(|s| guid(s.strip_suffix('>')?));
            let Some(rang) = a.jetes.iter().position(|(f, _)| Some(f.guid) == id) else {
                return 32;
            };
            let (rdn, parent) = couper(&dn);
            let Some(dest) = parent.and_then(|p| a.trouver(p)) else {
                return 32;
            };
            let classe = schema(&a.jetes[rang].0.classe);
            if !a.vue(dest, jetons, 0).expect("destination").autorise(droits::CREER, &[classe]) {
                return 50;
            }
            if a.trouver(&dn).is_some() {
                return 68;
            }
            a.reprendre(rang, dest, &valeur_rdn(rdn).expect("nom"));
            0
        })
    }
    fn reprendre(&mut self, rang: usize, dest: Guid, nom: &str) {
        let (mut f, groupes) = self.jetes.remove(rang);
        for cle in ["isDeleted", "lastKnownParent", "msDS-LastKnownRDN"] {
            f.valeurs.remove(cle);
        }
        (f.nom, f.parent, f.regles, f.isolee) = (nom.into(), Some(dest), vec![], false);
        let id = f.guid;
        self.fiches.push(f);
        for groupe in groupes {
            if let Some(i) = self.rang(groupe) {
                self.fiches[i].liens.entry("member".into()).or_default().push(id);
            }
        }
        self.toucher(id);
    }
    /// Un autre administrateur restaure l’objet supprimé qui portait ce nom.
    pub(crate) fn ramener(&mut self, nom: &str, parent: &str) {
        let rang = self.jetes.iter().position(|(f, _)| f.texte("msDS-LastKnownRDN").as_deref() == Some(nom));
        let dest = self.trouver(parent).expect("unité");
        self.reprendre(rang.expect("objet supprimé"), dest, nom);
    }
    pub(crate) fn effacer(&mut self, id: Guid) {
        self.fiches.retain(|f| f.guid != id);
        for f in &mut self.fiches {
            for rows in f.liens.values_mut() {
                rows.retain(|r| *r != id);
            }
            f.liens.retain(|_, rows| !rows.is_empty());
        }
        self.usn += 1;
    }
    pub(crate) fn deplacer(&mut self, operateur: &str, dn: &str, rdn: &str, parent: &str) -> u32 {
        let detail = json!({"nom":rdn,"parent":parent});
        self.recevoir(operateur, "déplacement", dn, detail, |a, jetons| {
            let (Some(id), Some(dest)) = (a.trouver(dn), a.trouver(parent)) else {
                return 32;
            };
            let f = a.fiche(id).expect("fiche");
            let Some(nom) = valeur_rdn(rdn) else {
                return 34;
            };
            let vue = a.vue(id, jetons, 0).expect("fiche");
            let classe = schema(&f.classe);
            let depart = vue.autorise(droits::SUPPRIMER, &[])
                || f.parent
                    .and_then(|p| a.vue(p, jetons, 0))
                    .is_some_and(|p| p.autorise(droits::SUPPRIMER_ENFANT, &[classe]));
            let arrivee = a
                .vue(dest, jetons, 0)
                .expect("destination")
                .autorise(droits::CREER, &[classe]);
            if !depart || !arrivee || !vue.autorise(droits::ECRIRE, &cibles("name")) {
                return 50;
            }
            if a.trouver(&format!("{rdn},{parent}")).is_some_and(|o| o != id) {
                return 68;
            }
            a.ranger(id, dest, &nom);
            0
        })
    }
    fn ranger(&mut self, id: Guid, parent: Guid, nom: &str) {
        let i = self.rang(id).expect("fiche");
        self.fiches[i].parent = Some(parent);
        self.fiches[i].nom = nom.into();
        self.toucher(id);
    }

    // Gestes d’un autre administrateur ou préparation du domaine. Sans droits
    // ni journal, ils changent la révision comme une écriture ordinaire.
    pub(crate) fn planter(&mut self, dn: &str, classe: &str) -> Guid {
        let id = empreinte(dn);
        self.fiches.push(Fiche {
            guid: id,
            parent: None,
            genre: String::new(),
            nom: dn.into(),
            classe: classe.into(),
            valeurs: BTreeMap::new(),
            liens: BTreeMap::new(),
            regles: vec![],
            isolee: false,
            proprietaire: droits::administrateurs(),
            cree: crate::clock::utc(),
            modifie: crate::clock::utc(),
            usn_cree: self.usn,
            usn: self.usn,
        });
        id
    }
    pub(crate) fn creer(&mut self, parent: Guid, genre: &str, nom: &str, classe: &str) -> Guid {
        self.usn += 1;
        let usn = self.usn;
        let id = empreinte(&format!("{usn}:{genre}={nom}"));
        self.planter(nom, classe);
        let f = self.fiches.last_mut().expect("fiche");
        f.guid = id;
        f.parent = Some(parent);
        f.genre = genre.into();
        id
    }
    /// Beaucoup de comptes ordinaires d’un coup, sans rechercher chaque chemin.
    pub(crate) fn peupler(&mut self, parent: Guid, nombre: u32) {
        for i in 0..nombre {
            self.creer(parent, "CN", &format!("Compte {i:04}"), "user");
            let f = self.fiches.last_mut().expect("fiche");
            for (nom, valeur) in [
                ("objectSid", droits::du_domaine(700_000 + i)),
                ("sAMAccountName", format!("compte{i:04}").into_bytes()),
                ("userAccountControl", b"512".to_vec()),
            ] {
                f.valeurs.insert(nom.into(), vec![valeur]);
            }
        }
    }
    pub(crate) fn dater(&mut self, dn: &str, jours: i64) {
        let id = self.trouver(dn).expect("fiche");
        let i = self.rang(id).expect("fiche");
        let t = crate::clock::utc() - time::Duration::days(jours);
        self.fiches[i].cree = t;
        self.fiches[i].modifie = t;
    }
    pub(crate) fn poser(&mut self, dn: &str, nom: &str, valeurs: &[&str]) {
        let rows = valeurs.iter().map(|v| v.as_bytes().to_vec()).collect();
        self.poser_octets(dn, nom, rows);
    }
    pub(crate) fn poser_octets(&mut self, dn: &str, nom: &str, valeurs: Vec<Vec<u8>>) {
        let id = self
            .trouver(dn)
            .unwrap_or_else(|| panic!("fiche absente : {dn}"));
        let i = self.rang(id).expect("fiche");
        let nom = attribut(nom).map_or(nom, |a| a.nom);
        if attribut(nom).is_some_and(|a| a.syntaxe == Lien) {
            let ids = valeurs
                .iter()
                .map(|v| self.trouver(&String::from_utf8_lossy(v)).expect("lien"))
                .collect::<Vec<_>>();
            self.fiches[i].liens.insert(nom.into(), ids);
        } else {
            self.fiches[i].valeurs.insert(nom.into(), valeurs);
        }
        self.fiches[i].valeurs.retain(|_, v| !v.is_empty());
        self.fiches[i].liens.retain(|_, v| !v.is_empty());
        self.toucher(id);
    }
    pub(crate) fn membre(&mut self, groupe: &str, objet: &str, present: bool) {
        let (g, o) = (
            self.trouver(groupe).expect("groupe"),
            self.trouver(objet).expect("objet"),
        );
        let i = self.rang(g).expect("groupe");
        let rows = self.fiches[i].liens.entry("member".into()).or_default();
        rows.retain(|r| *r != o);
        if present {
            rows.push(o);
        }
        if rows.is_empty() {
            self.fiches[i].liens.remove("member");
        }
        self.toucher(g);
    }
    pub(crate) fn emmener(&mut self, dn: &str, parent: &str) {
        let (id, dest) = (
            self.trouver(dn).expect("fiche"),
            self.trouver(parent).expect("destination"),
        );
        let nom = self.fiche(id).expect("fiche").nom.clone();
        self.ranger(id, dest, &nom);
    }
    pub(crate) fn regler(&mut self, dn: &str, regles: Vec<Regle>) {
        let id = self.trouver(dn).expect("fiche");
        let i = self.rang(id).expect("fiche");
        self.fiches[i].regles = regles;
        self.toucher(id);
    }
    pub(crate) fn regle(&mut self, dn: &str, regle: Regle) {
        let id = self.trouver(dn).expect("fiche");
        let mut regles = self.fiche(id).expect("fiche").regles.clone();
        regles.push(regle);
        self.regler(dn, regles);
    }
}
