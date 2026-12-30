//! Contrôle d’accès du serveur fictif. Écrit sans reprendre les fonctions de
//! la console, pour que celles-ci soient confrontées à un avis indépendant.
//! Référence : [MS-ADTS] 5.1.3.3, contrôle d’accès propre aux objets.
use super::annuaire::Guid;

pub(crate) const CREER: u32 = 0x1;
pub(crate) const SUPPRIMER_ENFANT: u32 = 0x2;
pub(crate) const LISTER: u32 = 0x4;
pub(crate) const LIRE: u32 = 0x10;
pub(crate) const ECRIRE: u32 = 0x20;
pub(crate) const VOIR: u32 = 0x80;
pub(crate) const SUPPRIMER: u32 = 0x1_0000;
pub(crate) const LIRE_DROITS: u32 = 0x2_0000;
pub(crate) const TOUT: u32 = 0xf_01ff;
const HERITABLE: u8 = 2;
const HERITIERS_SEULS: u8 = 8;
const HERITEE: u8 = 16;

pub(crate) type Sid = Vec<u8>;

/// S-1-a-b-c…, sous-autorités en petit-boutiste.
pub(crate) fn sid(autorite: u8, parties: &[u32]) -> Sid {
    let mut raw = vec![1, parties.len() as u8, 0, 0, 0, 0, 0, autorite];
    for part in parties {
        raw.extend(part.to_le_bytes());
    }
    raw
}
/// Domaine fictif S-1-5-21-1001-1002-1003.
pub(crate) fn du_domaine(rid: u32) -> Sid {
    sid(5, &[21, 1001, 1002, 1003, rid])
}
pub(crate) fn tout_le_monde() -> Sid {
    sid(1, &[0])
}
pub(crate) fn authentifies() -> Sid {
    sid(5, &[11])
}
pub(crate) fn soi() -> Sid {
    sid(5, &[10])
}
pub(crate) fn administrateurs() -> Sid {
    sid(5, &[32, 544])
}

/// Une entrée de contrôle. `objet` restreint à un attribut, un jeu de
/// propriétés ou une classe. `heritier` restreint l’héritage à une classe.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Regle {
    pub(crate) refus: bool,
    pub(crate) drapeaux: u8,
    pub(crate) masque: u32,
    pub(crate) objet: Option<Guid>,
    pub(crate) heritier: Option<Guid>,
    pub(crate) qui: Sid,
}
impl Regle {
    pub(crate) fn permet(qui: Sid, masque: u32) -> Self {
        Self {
            refus: false,
            drapeaux: 0,
            masque,
            objet: None,
            heritier: None,
            qui,
        }
    }
    pub(crate) fn refuse(qui: Sid, masque: u32) -> Self {
        Self {
            refus: true,
            ..Self::permet(qui, masque)
        }
    }
    pub(crate) fn sur(mut self, objet: Guid) -> Self {
        self.objet = Some(objet);
        self
    }
    pub(crate) fn transmise(mut self) -> Self {
        self.drapeaux |= HERITABLE;
        self
    }
    fn transmissible(&self) -> bool {
        self.drapeaux & HERITABLE != 0
    }
    fn recue(&self, classe: Guid) -> Self {
        let mut copie = self.clone();
        copie.drapeaux |= HERITEE;
        if copie.heritier.is_none_or(|voulue| voulue == classe) {
            copie.drapeaux &= !HERITIERS_SEULS;
        } else {
            copie.drapeaux |= HERITIERS_SEULS;
        }
        copie
    }
}

/// Ordre canonique : refus puis autorisations de l’objet, puis chaque parent
/// du plus proche au plus lointain, refus toujours en premier.
pub(crate) fn effectives<'a>(
    propres: &[Regle],
    parents: impl Iterator<Item = &'a [Regle]>,
    classe: Guid,
) -> Vec<Regle> {
    let mut out = Vec::new();
    let mut ajouter = |regles: Vec<Regle>| {
        for refus in [true, false] {
            out.extend(regles.iter().filter(|r| r.refus == refus).cloned());
        }
    };
    ajouter(propres.to_vec());
    for parent in parents {
        ajouter(
            parent
                .iter()
                .filter(|r| r.transmissible())
                .map(|r| r.recue(classe))
                .collect(),
        );
    }
    out
}

/// Les entrées sont lues dans l’ordre. Un refus sur un droit encore attendu
/// arrête, une autorisation retire les droits obtenus.
pub(crate) fn accorde(
    regles: &[Regle],
    jetons: &[Sid],
    objet: Option<&Sid>,
    voulu: u32,
    cibles: &[Guid],
) -> bool {
    let mut reste = voulu;
    for regle in regles {
        if regle.drapeaux & HERITIERS_SEULS != 0
            || regle.objet.is_some_and(|id| !cibles.contains(&id))
        {
            continue;
        }
        let concerne = if regle.qui == soi() {
            objet.is_some_and(|id| jetons.contains(id))
        } else {
            jetons.contains(&regle.qui)
        };
        if !concerne || regle.masque & reste == 0 {
            continue;
        }
        if regle.refus {
            return false;
        }
        reste &= !regle.masque;
        if reste == 0 {
            return true;
        }
    }
    false
}

/// Descripteur auto-relatif limité aux parties demandées par SD_FLAGS.
pub(crate) fn descripteur(proprietaire: &Sid, regles: &[Regle], isolee: bool, parties: u8) -> Vec<u8> {
    let mut entrees = Vec::new();
    for r in regles {
        let par_objet = r.objet.is_some() || r.heritier.is_some();
        let mut ace = vec![
            match (r.refus, par_objet) {
                (false, false) => 0,
                (true, false) => 1,
                (false, true) => 5,
                (true, true) => 6,
            },
            r.drapeaux,
            0,
            0,
        ];
        ace.extend(r.masque.to_le_bytes());
        if par_objet {
            let presents = u32::from(r.objet.is_some()) | 2 * u32::from(r.heritier.is_some());
            ace.extend(presents.to_le_bytes());
            ace.extend(r.objet.iter().flatten());
            ace.extend(r.heritier.iter().flatten());
        }
        ace.extend(&r.qui);
        let taille = ace.len() as u16;
        ace[2..4].copy_from_slice(&taille.to_le_bytes());
        entrees.extend(ace);
    }
    let mut sd = vec![0u8; 20];
    sd[0] = 1;
    let controle = 0x8000u16 | if isolee { 0x1000 } else { 0x0400 };
    if parties & 1 != 0 {
        let at = sd.len() as u32;
        sd[4..8].copy_from_slice(&at.to_le_bytes());
        sd.extend(proprietaire);
    }
    if parties & 4 != 0 {
        let at = sd.len() as u32;
        sd[16..20].copy_from_slice(&at.to_le_bytes());
        sd.extend([4, 0]);
        sd.extend((8 + entrees.len() as u16).to_le_bytes());
        sd.extend((regles.len() as u16).to_le_bytes());
        sd.extend([0, 0]);
        sd.extend(entrees);
    }
    let controle = controle | if parties & 4 != 0 { 4 } else { 0 };
    sd[2..4].copy_from_slice(&controle.to_le_bytes());
    sd
}
