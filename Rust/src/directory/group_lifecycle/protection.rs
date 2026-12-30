// MS-DTYP §2.4.6. Filtre conservateur sur la DACL auto-relative renvoyée
// par AD, jamais une attribution de droit. Un refus de suppression ou une
// ACL illisible bloque l’action. Seul le serveur décide des droits effectifs.
pub(in crate::directory) fn deletion_allowed(sd: &[u8], child: bool) -> Option<bool> {
    inspect(sd, child, |_| {}).map(|result| result.allowed)
}

// Seul un refus simple, direct et inconditionnel pour S-1-1-0, placé
// avant les autorisations, satisfait ce contrôle conservateur.
pub(in crate::directory) fn explicit_denial(sd: &[u8], parent: bool) -> Option<bool> {
    inspect(sd, parent, |_| {}).map(|result| result.denied_to_everyone)
}

/// Une entrée déjà contrôlée. Le bénéficiaire et le type d’objet restent
/// dans le lecteur natif et ne rejoignent jamais une vue.
pub(in crate::directory) struct Rule<'a> {
    pub(in crate::directory) kind: u8,
    pub(in crate::directory) flags: u8,
    pub(in crate::directory) mask: u32,
    pub(in crate::directory) object: Option<&'a [u8]>,
    pub(in crate::directory) trustee: &'a [u8],
}

struct Assessment {
    allowed: bool,
    denied_to_everyone: bool,
}

// Le résumé est purement descriptif. Aucune identité des bénéficiaires
// ne sort du lecteur et une erreur invalide le résumé complet.
pub(in crate::directory) fn entries(sd: &[u8], visit: impl FnMut(&Rule<'_>)) -> Option<()> {
    inspect(sd, false, visit).map(|_| ())
}

fn inspect(sd: &[u8], child: bool, mut visit: impl FnMut(&Rule<'_>)) -> Option<Assessment> {
    fn u16_at(data: &[u8], offset: usize) -> Option<u16> {
        Some(u16::from_le_bytes(
            data.get(offset..offset + 2)?.try_into().ok()?,
        ))
    }
    fn u32_at(data: &[u8], offset: usize) -> Option<u32> {
        Some(u32::from_le_bytes(
            data.get(offset..offset + 4)?.try_into().ok()?,
        ))
    }
    if sd.first() != Some(&1) || u16_at(sd, 2)? & 0x8004 != 0x8004 {
        return None;
    }
    let offset = u32_at(sd, 16)? as usize;
    if offset < 20 || offset % 4 != 0 {
        return None;
    }
    let acl = sd.get(offset..)?;
    let count = u16_at(acl, 4)?;
    if !matches!(acl.first(), Some(2 | 4)) || count == 0 {
        return None;
    }
    let mut entries = acl.get(8..usize::from(u16_at(acl, 2)?))?;
    let deletion = if child { 0x2 } else { 0x10000 | 0x40 };
    let mut allowed = true;
    let mut explicit = 0u32;
    let mut before_grants = true;
    for _ in 0..count {
        let size = usize::from(u16_at(entries, 2)?);
        if size < 16 || size % 4 != 0 {
            return None;
        }
        let ace = entries.get(..size)?;
        let mask = u32_at(ace, 4)?;
        // Une ACE d’objet peut précéder le SID d’un ou deux GUID.
        let mut object = None;
        let sid_start = if matches!(ace[0], 5 | 6 | 11 | 12) {
            let flags = u32_at(ace, 8)?;
            if flags > 3 || acl[0] != 4 {
                return None;
            }
            if flags & 1 != 0 {
                object = Some(ace.get(12..28)?);
            }
            12 + 16 * flags.count_ones() as usize
        } else {
            8
        };
        let sid = ace.get(sid_start..)?;
        let count = usize::from(*sid.get(1)?);
        if sid[0] != 1 || count > 15 || sid.len() < 8 + 4 * count {
            return None;
        }
        match ace[0] {
            0 | 5 | 9 | 11 => before_grants = false, // autorisation simple, objet ou rappel
            1 | 6 | 10 | 12 => {
                // DELETE, DELETE_TREE, GENERIC_ALL ou interdiction de lire
                // des propriétés. Ne pas déduire une absence d’un attribut caché.
                // Sur le parent, contrôler DELETE_CHILD. Un refus de
                // supprimer le parent lui-même concerne une autre cible.
                if before_grants
                    && ace[0] == 1
                    && ace[1] == 0
                    && sid == [1, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0]
                {
                    explicit |= mask;
                }
                if ace[1] & 8 == 0 && mask & (deletion | 0x1000_0000 | 0x10 | 0x8000_0000) != 0 {
                    allowed = false;
                }
            }
            _ => return None,
        }
        visit(&Rule {
            kind: ace[0],
            flags: ace[1],
            mask,
            object,
            trustee: &sid[..8 + 4 * count],
        });
        entries = entries.get(size..)?;
    }
    Some(Assessment {
        allowed,
        denied_to_everyone: explicit & deletion == deletion,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn descriptor(mask: u32) -> Vec<u8> {
        let mut sd = vec![0u8; 48];
        sd[0] = 1;
        sd[2..4].copy_from_slice(&0x8004u16.to_le_bytes());
        sd[16] = 20;
        sd[20] = 4;
        sd[22] = 28;
        sd[24] = 1;
        sd[28] = 1;
        sd[30] = 20;
        sd[32..36].copy_from_slice(&mask.to_le_bytes());
        sd[36..].copy_from_slice(&[1, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0]);
        sd
    }
    #[test]
    fn only_direct_everyone_denials_satisfy_the_gate() {
        let mut sd = descriptor(2);
        assert_eq!(explicit_denial(&sd, true), Some(true));
        assert_eq!(explicit_denial(&sd, false), Some(false));
        assert_eq!(deletion_allowed(&sd, true), Some(false));
        assert_eq!(deletion_allowed(&sd, false), Some(true));
        sd[44] = 1;
        assert_eq!(explicit_denial(&sd, true), Some(false));
        assert_eq!(deletion_allowed(&sd, true), Some(false));
        let mut sd = descriptor(0x10040);
        assert_eq!(explicit_denial(&sd, false), Some(true));
        assert_eq!(explicit_denial(&sd, true), Some(false));
        for n in 0..sd.len() {
            assert_eq!(explicit_denial(&sd[..n], false), None);
            assert_eq!(deletion_allowed(&sd[..n], false), None);
        }
        for flag in [0x08, 0x10, 0x01] {
            sd[29] = flag;
            assert_eq!(explicit_denial(&sd, false), Some(false));
        }
        for mask in [0x40, 0x10000, 0x10, 0x1000_0000] {
            let sd = descriptor(mask);
            assert_eq!(explicit_denial(&sd, false), Some(false));
            assert_eq!(deletion_allowed(&sd, false), Some(false));
        }
    }
    #[test]
    fn separate_denials_can_cover_the_two_ou_rights() {
        let mut sd = descriptor(0x40);
        sd.extend_from_slice(&descriptor(0x10000)[28..]);
        sd[22] = 48;
        sd[24] = 2;
        assert_eq!(explicit_denial(&sd, false), Some(true));
        sd[28] = 0;
        assert_eq!(explicit_denial(&sd, false), Some(false));
        sd[28] = 1;
        sd[50] = 64;
        assert_eq!(explicit_denial(&sd, false), None);
        assert_eq!(deletion_allowed(&sd, false), None);
    }
}
