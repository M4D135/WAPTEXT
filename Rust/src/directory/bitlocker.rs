//! Clé de récupération BitLocker d’un seul poste, à la demande.
//! La liste ne demande jamais la clé. La clé choisie reste ici, se copie une
//! seule fois et ne laisse ni reçu ni historique. Aucune écriture.
use super::*;

const NO_KEY: &str =
    "Clé illisible avec ce compte. Vérifiez le droit de lecture des clés BitLocker de ce poste.";
const ODD_KEY: &str = "Cette clé n’a pas le format attendu. Elle n’est ni montrée ni copiée.";
const REFRESH: &str = "Relisez les clés de ce poste avant de copier.";
const DOUBTFUL: &str = "Ce poste n’est pas identifié avec certitude dans le relevé. Actualisez le parc et vérifiez sa fiche dans Postes.";
/// Clés listées par poste, les plus récentes.
pub(super) const LIMIT: usize = 20;

/// Un seul poste du relevé porte ce nom, et son identité ne fait aucun doute.
pub(crate) fn sole(hosts: &[Value], target: &str) -> Result<()> {
    let short = |s: &str| s.split('.').next().unwrap_or_default().to_lowercase();
    let (asked, wanted) = (target.trim().trim_end_matches('.'), short(target.trim()));
    let found = (0..hosts.len())
        .filter(|&i| {
            [field(&hosts[i], "name"), field(&hosts[i], "fqdn")]
                .iter()
                .any(|n| !n.is_empty() && short(n) == wanted)
        })
        .collect::<Vec<_>>();
    match found[..] {
        [i] if crate::domenia::sure(hosts, i)
            && (!asked.contains('.') || field(&hosts[i], "fqdn").eq_ignore_ascii_case(asked)) =>
        {
            Ok(())
        }
        _ => Err(DOUBTFUL.into()),
    }
}

/// Huit groupes de six chiffres. Chaque groupe est un multiple de 11 sur 16 bits.
fn expected(key: &str) -> bool {
    let groups = key.split('-').collect::<Vec<_>>();
    groups.len() == 8
        && groups.iter().all(|g| {
            g.len() == 6
                && g.bytes().all(|b| b.is_ascii_digit())
                && g.parse::<u32>().is_ok_and(|n| n % 11 == 0 && n < 720_896)
        })
}
/// Ce que Windows affiche au démarrage : les huit premiers caractères de l’identifiant.
#[cfg(any(windows, test))]
pub(super) fn label(guid: Option<&[u8]>) -> Option<String> {
    let first: [u8; 4] = guid.filter(|g| g.len() == 16)?[..4].try_into().ok()?;
    Some(format!("{:08X}", u32::from_le_bytes(first)))
}

impl Directory {
    pub(super) fn bitlocker(&mut self, v: &Value) -> Data {
        permitted(false)?;
        let (action, id) = (field(v, "action"), field(v, "id"));
        let listing = action == "BitLocker";
        if v.as_object().map(|o| o.len()) != Some(if listing { 2 } else { 3 })
            || !listing && !group_lifecycle::guid(id)
        {
            return Err(REFRESH.into());
        }
        let name = target(field(v, "target"))?;
        let secret = format!("{name}|{id}");
        if action == "CopyBitLocker" {
            self.copy_secret(&secret, REFRESH)?;
            return Ok(
                json!({"left":COPY_LIFE.as_secs(),"message":"Clé copiée une seule fois. Le presse-papiers est vidé après 30 secondes s’il n’a pas changé."}),
            );
        }
        // Relire la liste laisse la clé déjà prête. En préparer une autre la remplace.
        if !listing {
            self.reset_laps();
        }
        #[cfg(any(windows, test))]
        {
            let read = self.with_account(Scope::Directory, |credential| {
                if credential.is_some_and(|c| !c.domain_account()) {
                    return Err(CREDENTIAL.into());
                }
                system::with_user(credential, || {
                    if listing {
                        ldap::bitlocker::list(&name).map(|data| (data, None))
                    } else {
                        ldap::bitlocker::key(&name, id).map(|key| (Value::Null, key))
                    }
                })
            })?;
            if listing {
                return Ok(read.0);
            }
            let password = read.1.ok_or(NO_KEY)?;
            if !expected(&password) {
                return Err(ODD_KEY.into());
            }
            self.keep(secret, password, Value::Null);
            Ok(json!({"id":id,"left":LAPS_LIFE.as_secs()}))
        }
        #[cfg(not(any(windows, test)))]
        {
            let _ = (secret, NO_KEY, ODD_KEY, expected);
            Err(WINDOWS.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn une_cle_inattendue_n_est_pas_acceptee() {
        let good = ["000011"; 8].join("-");
        assert!(expected(&good) && expected(&["720885"; 8].join("-")));
        for bad in [
            "",
            &["000011"; 7].join("-"),
            &["000012"; 8].join("-"),
            &["720896"; 8].join("-"),
            &["00011"; 8].join("-"),
            &["+00011"; 8].join("-"),
            &format!("{good} "),
        ] {
            assert!(!expected(bad), "{bad}");
        }
        assert_eq!(
            label(Some(&[
                0x78, 0x56, 0x34, 0x12, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
            ]))
            .as_deref(),
            Some("12345678")
        );
        assert!(label(None).is_none() && label(Some(&[1; 15])).is_none());
    }
    #[test]
    fn le_poste_est_unique_dans_le_releve() {
        let host = |name: &str, uuid: &str| json!({"name":name,"fqdn":format!("{name}.wxdemo.local"),"uuid":uuid});
        let hosts = [
            host("PC-1", "11111111-2222-4333-8444-555555555551"),
            host("PC-2", "11111111-2222-4333-8444-555555555552"),
        ];
        assert!(sole(&hosts, "pc-1").is_ok() && sole(&hosts, "PC-1.wxdemo.local").is_ok());
        for bad in ["PC-3", "", "PC-1.ailleurs.test", "PC"] {
            assert!(sole(&hosts, bad).is_err(), "{bad}");
        }
        let twins = [
            hosts[0].clone(),
            host("PC-1", "11111111-2222-4333-8444-555555555553"),
        ];
        assert!(sole(&twins, "PC-1").is_err());
        // Le même nom court dans deux domaines : deux postes sûrs, aucun choix possible.
        let mut elsewhere = hosts[1].clone();
        elsewhere["name"] = json!("PC-1");
        elsewhere["fqdn"] = json!("PC-1.autre.test");
        assert!(sole(&[hosts[0].clone(), elsewhere], "PC-1").is_err());
    }
}
