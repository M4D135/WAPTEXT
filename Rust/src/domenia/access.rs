//! Comparer deux parcours explicitement relus. Les fiches datées restent
//! intactes. Un DN seul ne suffit pas à reconnaître un groupe recréé.
mod comparison;
mod markers;
use super::*;
use crate::{directory::relation_in_scope, formats, studio::escape as e};
pub(super) use markers::Marker;

/// Repères fonctionnels uniquement. Afficher cette aide ne sonde aucun
/// service et ne remplace ni les contrôles de la fiche ni ceux du serveur.
pub(super) fn rights_panel(out: &mut String) {
    const LDAP: &str = "LDAP signé et chiffré · TCP 389";
    const RPC: &str = "RPC · TCP 135 et ports négociés";
    const SMB: &str = "SMB · TCP 445";
    const AD: &str = "Annuaire";
    const POST: &str = "Postes distants";
    const LOCAL: &str = "Session Windows";
    const DISK: &str = "Fichiers locaux";
    const READ: &str = "Lecture";
    const CHANGE: &str = "Modification";
    const REMOVE: &str = "Suppression";
    // Le dernier champ associe la ligne à la fonction et à ses dépendances.
    // Les états d’affichage ne sont jamais une autorisation du serveur.
    let rows = [
        (AD, READ, "Arbre, recherche et fiche", AD, "Lister les objets de la branche et lire les propriétés demandées.", LDAP, "Annuaire"),
        (AD, READ, "Comparer les groupes et lire les membres principaux", AD, "Lire les liens, les SID et les identifiants des groupes du parcours. Une lecture limitée laisse le résultat indéterminé.", LDAP, "nestedGroups"),
        (AD, READ, "Propriétaire et autorisations", AD, "Lire le propriétaire et la liste de contrôle de la fiche. Une fiche visible ne suffit pas pour lire sa délégation.", LDAP, "privileges adDelegation"),
        (AD, READ, "Équipe d’un responsable", AD, "Lire le responsable de chaque compte de l’unité choisie. Un compte dont le responsable n’est pas lisible n’apparaît pas.", LDAP, "adTeam"),
        (AD, READ, "Usages visibles d’un groupe", AD, "Lire le gestionnaire des unités, des postes et des groupes, puis la liste de contrôle des unités déjà chargées dans l’arbre.", LDAP, "adGroupUse privileges adDelegation"),
        (AD, READ, "Relire un champ technique", AD, "Lire le champ LDAP choisi, sa définition dans le schéma et les autorisations de la fiche. Sans ces autorisations, une absence reste indéterminée.", LDAP, "adFieldRead"),
        (AD, READ, "Stratégies d’un compte", AD, "Lire le compte et ses unités parentes, les liens et titres de stratégie. Pour un utilisateur, lire aussi la stratégie de mot de passe.", LDAP, "adPolicy"),
        (AD, READ, "État des contrôleurs", AD, "Lire les propriétés RootDSE publiées par les contrôleurs identifiés par Windows, dans la limite de 16.", LDAP, "adHealth"),
        (AD, READ, "Services et réplication du contrôleur choisi", AD, "Consulter l’état des services via SCM et les partenaires de réplication entrante via NTDS. Chaque accès demande ses propres droits de lecture.", "RPC SCM et NTDS · TCP 135 et ports négociés, SMB selon la configuration", "adHealth adHealthLive"),
        (AD, READ, "Dernière connexion", AD, "Lire la date locale du compte sur le contrôleur de session et le PDC identifié.", LDAP, "lastLogons"),
        (AD, READ, "Verrouillages récents", AD, "Lire le journal Sécurité du contrôleur retenu. L’accès à la fiche ne suffit pas.", "LDAP puis journal Windows distant · RPC avec Kerberos", "lockouts"),
        (AD, READ, "Qui a modifié un compte ou un groupe", AD, "Lire le journal Sécurité de chaque contrôleur interrogé. L’audit Windows doit garder ces modifications.", "LDAP puis journal Windows distant · RPC avec Kerberos", "adChanges"),
        (AD, READ, "Comptes à privilèges et comptes de service", AD, "Lire le responsable, le nom principal de service, la protection, la délégation et les groupes de chaque compte. Une valeur illisible reste non vérifiable.", LDAP, "adHygiene adAccountReview"),
        (AD, CHANGE, "Modifier une fiche", AD, "Écrire la propriété choisie sur cet objet. Un changement de responsable demande aussi la lecture de la personne.", LDAP, "directoryEdit"),
        (AD, CHANGE, "Modifier un champ technique", AD, "Lire puis écrire le champ LDAP choisi sur cet utilisateur. Une valeur actuelle non accessible bloque la modification.", LDAP, "directoryEdit technicalEdit"),
        (AD, CHANGE, "Activer un compte", AD, "Écrire les indicateurs du compte. Relire le statut de la cible.", LDAP, "enableAccount"),
        (AD, CHANGE, "Désactiver un compte", AD, "Écrire les indicateurs du compte après contrôle des protections.", LDAP, "accountDisable"),
        (AD, CHANGE, "Déverrouiller un utilisateur", AD, "Écrire l’état de verrouillage du compte utilisateur.", LDAP, "unlockAccount"),
        (AD, CHANGE, "Renforcer les options de sécurité", AD, "Modifier les indicateurs de sécurité pris en charge après relecture de l’utilisateur. Le droit de réinitialisation ne suffit pas.", LDAP, "accountHarden"),
        (AD, CHANGE, "Rétablir l’expiration du mot de passe", AD, "Retirer une exemption existante dans les indicateurs du compte.", LDAP, "accountEnforceExpiry"),
        (AD, CHANGE, "Échéance du compte", AD, "Écrire la date d’expiration du compte.", LDAP, "accountExpiry"),
        (AD, CHANGE, "Changement obligatoire", AD, "Écrire le marqueur de changement du mot de passe.", LDAP, "accountForceChange"),
        (AD, CHANGE, "Changer le mot de passe", AD, "Droit de changement et connaissance du mot de passe actuel.", LDAP, "passwordChange"),
        (AD, CHANGE, "Réinitialiser le mot de passe", AD, "Droit étendu de réinitialisation. Vérifier aussi le droit d’imposer le prochain changement si demandé.", LDAP, "passwordReset"),
        (AD, CHANGE, "Ajouter un membre", AD, "Modifier les membres sur le groupe concerné. Le droit d’écrire sur la fiche du membre ne suffit pas.", LDAP, "groupAdd"),
        (AD, CHANGE, "Retirer un membre", AD, "Modifier les membres directs du groupe. Les liens indirects et principaux sont exclus.", LDAP, "groupRemove"),
        (AD, CHANGE, "Créer un compte désactivé", AD, "Créer un utilisateur dans l’unité parente et écrire ses attributs.", LDAP, "accountCreate"),
        (AD, CHANGE, "Créer un groupe", AD, "Créer un groupe dans l’unité parente.", LDAP, "groupCreate"),
        (AD, CHANGE, "Créer une unité", AD, "Créer une unité d’organisation dans l’unité parente.", LDAP, "ouCreate"),
        (AD, REMOVE, "Supprimer un groupe", AD, "Supprimer l’objet ou un enfant de cette classe dans son unité. Les protections et les liens détectés peuvent bloquer l’opération.", LDAP, "groupDelete"),
        (AD, REMOVE, "Supprimer un compte désactivé ou une unité vide", AD, "Droit de suppression sur l’objet ou dans le parent pour cette classe. Vérifier la protection et les dépendances avant toute confirmation.", LDAP, "adRetire leafDelete"),
        (AD, READ, "Lire la corbeille de l’annuaire", AD, "Lister et lire le conteneur des objets supprimés. Ce droit se délègue à part, souvent aux seuls administrateurs.", LDAP, "adRecycle"),
        (AD, CHANGE, "Restaurer un objet supprimé", AD, "Droit étendu de réanimation sur le domaine, écriture sur l’objet supprimé et création d’un enfant de cette classe à destination.", LDAP, "recycleRestore"),
        (AD, REMOVE, "Annuler la création d’une unité", AD, "Supprimer l’unité créée après contrôle de son identité, de son contenu et de sa protection.", LDAP, "ouDelete"),
        (AD, CHANGE, "Déplacer un utilisateur", AD, "Écrire son nom, créer un enfant de cette classe à destination et disposer du droit de suppression sur l’objet ou au départ.", LDAP, "userMove"),
        (AD, CHANGE, "Déplacer un groupe", AD, "Créer un groupe à destination et disposer du droit de suppression sur l’objet ou au départ. Vérifier la catégorie et les liens.", LDAP, "groupMove"),
        (AD, CHANGE, "Déplacer un poste", AD, "Créer un objet ordinateur à destination et disposer du droit de suppression sur l’objet ou au départ.", LDAP, "Ou move"),
        ("Postes", CHANGE, "Renommer un poste distant", AD, "Disposer des droits de renommage sur le poste et sur son compte dans le domaine.", "LDAP et API Windows du poste distant", "Renommer rename"),
        (AD, READ, "Lire un mot de passe géré", "LAPS", "Lire la propriété protégée et, si nécessaire, disposer du droit de déchiffrement.", "LDAP signé et chiffré puis déchiffrement Windows si nécessaire", "Laps"),
        (AD, READ, "Lire les stratégies liées à une unité", AD, "Lire les liens et le blocage d’héritage de l’unité et de ses parentes, puis le nom des stratégies.", LDAP, "adUnitPolicy"),
        (AD, READ, "Lire une clé BitLocker", AD, "Lire la propriété protégée de l’objet de récupération placé sous le poste. Ce droit se délègue à part.", LDAP, "bitlocker"),
        ("Postes", READ, "Ouvrir le partage C$", POST, "Accéder au partage administratif et aux fichiers demandés. Contrôler les sessions SMB existantes.", SMB, "Partage"),
        ("Postes", READ, "Lire le cache des paquets", POST, "Lire les dossiers de cache de l’agent distant.", SMB, "Cache"),
        ("Postes", READ, "Lire les journaux de l’agent", POST, "Lire les dossiers de journaux de l’agent distant.", SMB, "Journaux"),
        ("Postes", READ, "État du service WAPT", POST, "Interroger le gestionnaire de services et l’état du service.", RPC, "Service"),
        ("Postes", CHANGE, "Démarrer le service WAPT", POST, "Interroger et démarrer le service sur le poste.", RPC, "Service startService"),
        ("Postes", CHANGE, "Relancer le service WAPT", POST, "Interroger, arrêter puis démarrer le service sur le poste.", RPC, "Service restartService"),
        ("Postes", READ, "Lire les services Windows d’un poste", POST, "Lire WMI à distance.", RPC, "Toolbox services"),
        ("Postes", CHANGE, "Démarrer, arrêter ou relancer un service Windows", POST, "Exécuter des méthodes WMI à distance. Un administrateur du poste en dispose.", RPC, "Toolbox services serviceChange"),
        ("Postes", READ, "Lire les stratégies appliquées", POST, "Lire WMI à distance. La comparaison demande aussi la lecture des unités du poste dans l’annuaire.", RPC, "Toolbox appliedPolicies"),
        ("Postes", CHANGE, "Demander le traitement des stratégies", POST, "Lancer la commande de Windows par WMI à distance. Un administrateur du poste en dispose.", RPC, "Toolbox appliedPolicies policyRefresh"),
        ("Postes", READ, "Lire les arrêts et les plantages", POST, "Lire les journaux Windows par WMI à distance.", RPC, "history"),
        ("Postes", READ, "Lire les sessions ouvertes", POST, "Interroger les services Bureau à distance du poste.", "RPC et SMB", "Toolbox sessions"),
        ("Postes", CHANGE, "Écrire à une session ou la fermer", POST, "Contrôler la session d’une autre personne.", "RPC et SMB", "Toolbox sessions sessionActions"),
        ("Postes", READ, "Lire l’approbation du domaine", POST, "Interroger le service Netlogon du poste.", "RPC et SMB", "Toolbox trust"),
        ("Postes", READ, "Lire les administrateurs locaux", POST, "Lire la base des comptes du poste.", "RPC et SMB", "Toolbox localAdmins"),
        ("Postes", CHANGE, "Même geste sur dix postes", POST, "Disposer des mêmes droits sur chacun des postes.", "RPC et SMB", "Toolbox series"),
        ("Postes", CHANGE, "Prévenir puis redémarrer", POST, "Disposer du droit d’arrêt à distance sur le poste.", "RPC et SMB", "Reboot planRestart"),
        ("Postes", CHANGE, "Redémarrer un poste distant", POST, "Disposer du droit d’arrêt à distance sur le poste. Vérifier les sessions des utilisateurs.", RPC, "Reboot restart"),
        ("Réseau", READ, "Ping d’un poste", LOCAL, "Résoudre le nom du poste et recevoir sa réponse à la demande d’écho. Aucun droit AD n’est déduit de la réponse.", "DNS et ICMP", "Ping"),
        ("Local", READ, "Consulter les copies d’annuaire", LOCAL, "Lire les relevés du profil local. Les opérations de mise à jour par LDAP sont distinctes.", DISK, "adDesk adIndex"),
        ("Local", CHANGE, "Entretenir les copies d’annuaire", LOCAL, "Lire et écrire dans le dossier du profil. Vérifier la sauvegarde avant la rotation.", DISK, "adDesk adMaintenance"),
        ("Local", CHANGE, "Exporter un bilan de l’annuaire", LOCAL, "Écrire le fichier de synthèse dans un emplacement à accès restreint.", DISK, "adReport"),
    ];
    out.push_str(r#"<details class="card ad-rights"><summary>Quelles autorisations pour chaque opération ?</summary><p>Prérequis à vérifier avec le profil affecté dans Configuration → Comptes. Les droits réels dépendent de l’objet et de la délégation. Cette aide ne teste aucun accès.</p><details class="ad-rules"><summary>Comprendre les contrôles et les transports</summary><ul><li>Les préférences indiquent les fonctions masquées. Elles ne prouvent aucun accès. Consultez la délégation sur la fiche relue avant intervention.</li><li>Le profil Annuaire est distinct du profil Postes distants. La lecture des mots de passe gérés relève du profil LAPS.</li><li>Les ports indiqués sont usuels. RPC peut nécessiter des ports dynamiques. Un ping réussi ne valide ni le partage SMB ni la lecture du journal Sécurité.</li><li>Les contrôles locaux ne sollicitent aucun poste. La copie CSV inclut uniquement les lignes de cette aide, sans identité de session.</li></ul></details><div class="ws-scroll"><table aria-label="Prérequis des opérations d’annuaire"><thead><tr><th>Opération</th><th>Famille</th><th>Effet</th><th>Profil</th><th>Droit à vérifier</th><th>Transport</th><th>Préférence</th></tr></thead><tbody>"#);
    for (family, effect, operation, account, permission, transport, feature) in rows {
        let _ = write!(
            out,
            r#"<tr data-key="{feature}"><th scope="row">{operation}</th><td>{family}</td><td>{effect}</td><td>{account}</td><td>{permission}</td><td>{transport}</td><td>À vérifier</td></tr>"#
        );
    }
    out.push_str("</tbody></table></div><small>Les droits WAPT et le statut d’administrateur local ne prouvent aucune délégation d’annuaire. Une autorisation ne réactive pas une fonction désactivée.</small></details>");
}

pub(super) fn field_rights(out: &mut String, row: &Value) {
    let rights = &row["fieldRights"];
    let Some(rights) = rights.as_object() else {
        out.push_str(r#"<small class="ad-field-rights ad-delegation">Droits sur les champs de la fiche inconnus. La liste des attributs modifiables est absente ou incomplète.</small>"#);
        return;
    };
    let kind = field(row, "kind");
    let count = rights
        .values()
        .filter(|v| v.as_bool() == Some(true))
        .count();
    let _ = write!(
        out,
        r#"<details class="ad-field-rights ad-delegation"><summary>Droits sur les champs de la fiche · {count} sur {} signalés modifiables</summary><p>Indications de l’annuaire pour le compte actif et l’objet relu. Ces indices de champ sont distincts des autorisations héritées.</p><div class="ws-scroll"><table><thead><tr><th>Champ ou opération</th><th>Écriture</th></tr></thead><tbody>"#,
        rights.len()
    );
    let mut add = |key: &str, title: &str| {
        let state = match rights.get(key).and_then(Value::as_bool) {
            Some(true) => "Signalée",
            Some(false) => "Non signalée",
            None => "Inconnue",
        };
        let _ = write!(
            out,
            "<tr><th scope=\"row\">{}</th><td>{state}</td></tr>",
            e(title)
        );
    };
    for (key, label) in crate::directory::account_edit::fields(kind) {
        add(key, label);
    }
    if kind == "user" {
        add("accountExpires", "Expiration du compte");
        add(
            "pwdLastSet",
            "Changement obligatoire à la prochaine connexion",
        );
    } else if kind == "group" {
        add("member", "Membres directs du groupe");
    }
    out.push_str("</tbody></table></div>");
    let mut origins = Vec::new();
    if kind == "group" {
        origins.push(("Ajouter ou retirer un compte", &row["fieldRights"]["member"],"Le contrôle porte sur les membres du groupe. Les comptes protégés et les groupes imbriqués restent exclus."));
    } else {
        origins.push((
            "Activer ou désactiver",
            &row["delegation"]["enable"],
            "Le compte doit aussi satisfaire les protections de la console et du serveur.",
        ));
        if kind == "user" {
            origins.push((
                "Déverrouiller",
                &row["delegation"]["unlock"],
                "Une relecture doit confirmer le verrouillage actuel.",
            ));
            origins.push((
                "Fixer une échéance",
                &row["fieldRights"]["accountExpires"],
                "La date et l’état du compte sont relus avant confirmation.",
            ));
            origins.push((
                "Imposer un changement de mot de passe",
                &row["fieldRights"]["pwdLastSet"],
                "La réinitialisation relève d’un droit distinct.",
            ));
        }
    }
    out.push_str("<h4>Conséquences pour cette fiche</h4><ul>");
    for (title, hint, why) in origins {
        let signal = match hint.as_bool() {
            Some(true) => "écriture signalée",
            Some(false) => "écriture non signalée",
            None => "délégation indéterminée",
        };
        let _ = write!(out, "<li><strong>{title}</strong> · {signal}. {why}</li>");
    }
    out.push_str("</ul><small>La modification de l’objet reste soumise aux règles du serveur et aux contrôles de la console. Le droit de réinitialiser un mot de passe n’est pas déduit de ces champs.</small></details>");
}

// Seule la fiche native relue fournit une cible. La réponse ne dure que le
// temps du rendu et ne rejoint ni l’historique, ni les copies de travail.
impl State {
    pub(super) fn read_delegation(&self, input: &Value, read: &mut Read) -> Data {
        if input != &json!({"op":"adDelegation"}) {
            return Err(STALE.into());
        }
        let row = self
            .recovery_object()
            .filter(|v| {
                matches!(field(v, "kind"), "user" | "group" | "computer")
                    && relation_in_scope(field(v, "dn"))
            })
            .ok_or(REREAD)?;
        let request = json!({"action":"DirectoryDelegation","id":row["id"],"dn":row["dn"],"kind":row["kind"]});
        let Ok(mut summary) = read(&request) else {
            return Ok(json!({"unavailable":true}));
        };
        let count = |v: &Value| v.as_u64().is_some_and(|n| n <= 4096);
        let pairs = |v: &Value, n: usize| {
            v.as_array().is_some_and(|rows| {
                rows.len() == n
                    && rows.iter().all(|row| {
                        row.as_array()
                            .is_some_and(|pair| pair.len() == 2 && pair.iter().all(count))
                    })
            })
        };
        let sid = field(&summary, "owner");
        if summary["id"] != row["id"]
            || !summary["protected"].is_boolean()
            || !sid.starts_with("S-1-")
            || sid.len() > 192
            || !sid[4..].bytes().all(|v| v == b'-' || v.is_ascii_digit())
            || !pairs(&summary["counts"], 3)
            || !pairs(&summary["properties"], 2)
            || !count(&summary["scoped"])
            || !count(&summary["conditional"])
        {
            return Err(INVALID.into());
        }
        summary["at"] = json!(stamp());
        Ok(summary)
    }
}

pub(super) fn delegation_panel(out: &mut String, row: &Value, acl: &Value) {
    let _ = write!(
        out,
        r#"<details class="ad-acl ad-delegation"{}><summary>Propriétaire et autorisations de la fiche</summary><button class="outline" type="button" data-op="adDelegation">Lire la délégation</button>"#,
        if acl.is_null() { "" } else { " open" }
    );
    if acl["unavailable"] == true {
        out.push_str(r#"<p class="ws-alert">Délégation indisponible. Relisez la fiche et vérifiez les droits de lecture. Aucune conclusion possible.</p>"#);
    } else if acl.is_object() {
        let _ = write!(
            out,
            "<p>{} · Propriétaire (SID) · <code>{}</code></p><p>{}</p>",
            formats::text(field(acl, "at")),
            e(field(acl, "owner")),
            if acl["protected"] == true {
                "Liste protégée contre l’héritage automatique"
            } else {
                "Liste non protégée contre l’héritage automatique"
            }
        );
        delegation_context(out, row, acl);
        out.push_str(r#"<div class="ws-scroll"><table><thead><tr><th>Entrées de la liste de contrôle</th><th>Autorisations</th><th>Refus</th></tr></thead><tbody>"#);
        for (label, pair) in [
            ("Directes", &acl["counts"][0]),
            ("Héritées", &acl["counts"][1]),
            ("Destinées aux descendants seuls", &acl["counts"][2]),
            (
                "Dont lecture de propriétés sur cet objet",
                &acl["properties"][0],
            ),
            (
                "Dont écriture de propriétés sur cet objet",
                &acl["properties"][1],
            ),
        ] {
            let _ = write!(
                out,
                r#"<tr><th scope="row">{label}</th><td>{}</td><td>{}</td></tr>"#,
                pair[0], pair[1]
            );
        }
        let _=write!(out,"</tbody></table></div><p>Entrées de type objet · {} · Entrées conditionnelles ou de rappel · {}</p>",acl["scoped"],acl["conditional"]);
        out.push_str("<small>Les compteurs de propriétés peuvent se recouper. Ils comptent uniquement les indicateurs explicites de lecture ou d’écriture. Les règles concernent plusieurs bénéficiaires et ne permettent pas de déduire un droit effectif pour le compte actif.</small>");
    }
    out.push_str("</details>");
}

fn delegation_context(out: &mut String, row: &Value, acl: &Value) {
    let kind = match field(row, "kind") {
        "group" => "Groupe",
        "computer" => "Poste",
        _ => "Utilisateur",
    };
    let _ = write!(
        out,
        "<p>{kind} · {} · Profil Annuaire · Fiche du {}</p>",
        e(field(row, "name")),
        formats::cell(field(row, "localDate"))
    );
    let number = |v: &Value| v.as_u64().unwrap_or_default();
    let effective_scope = number(&acl["counts"][0][0])
        + number(&acl["counts"][0][1])
        + number(&acl["counts"][1][0])
        + number(&acl["counts"][1][1]);
    let children = number(&acl["counts"][2][0]) + number(&acl["counts"][2][1]);
    let _=write!(out,"<p>{effective_scope} entrées concernent cet objet. Les {children} entrées pour les seuls descendants sont exclues de ce total.</p>");
    if number(&acl["conditional"]) > 0 || number(&acl["scoped"]) > 0 {
        out.push_str("<p>Des règles dépendent du type d’objet ou de conditions particulières. Les totaux ne précisent pas quels champs sont concernés.</p>");
    }
    let hint = if row["kind"] == "group" {
        &row["fieldRights"]["member"]
    } else {
        &row["delegation"]["enable"]
    };
    let op = if row["kind"] == "group" {
        "Membres directs"
    } else {
        "Activation du compte"
    };
    let reason=match hint.as_bool(){
        Some(true)=>"écriture signalée sur la fiche. La relecture avant confirmation reste nécessaire.",
        Some(false)=>"écriture non signalée sur la fiche. Vérifiez la délégation du profil Annuaire avant toute intervention.",
        None=>"indication absente sur la fiche. Le propriétaire et le nombre d’autorisations ne suffisent pas pour conclure.",
    };
    let _ = write!(out, "<p><strong>{op}</strong> · {reason}</p>");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn object_specific_context_does_not_infer_member_rights_from_rule_totals() {
        let acl = json!({"counts":[[1,1],[2,0],[5,1]],"scoped":2,"conditional":0});
        let mut html = String::new();
        delegation_context(&mut html, &json!({"name":"A & B","kind":"group"}), &acl);
        assert!(
            html.contains("A &amp; B")
                && html.contains("4 entrées concernent cet objet")
                && html.contains("6 entrées pour les seuls descendants")
        );
        assert!(html.contains("indication absente") && !html.contains("écriture signalée"));
    }

    #[test]
    fn delegation_requires_a_fresh_card_and_expires_after_rendering() {
        let row = json!({"id":"11111111-2222-4333-8444-555555555555","kind":"group",
            "dn":format!("CN=Lecture,{}",crate::enterprise::active().scope),"name":"Lecture","account":"lecture"});
        let mut state = State::default();
        let mut never = |_: &Value| -> Data { panic!("Lecture inattendue") };
        let action = json!({"op":"adDelegation"});
        for input in [
            json!({"op":"list","kind":"group"}),
            json!({"op":"peek","key":"0"}),
        ] {
            let reply = state
                .run(&input, &[], &[], &mut |q| {
                    Ok(json!({"op":q["op"],"rows":[row]}))
                })
                .unwrap();
            assert!(!field(&reply, "html").contains(r#"data-op="adDelegation""#));
            assert!(state.run(&action, &[], &[], &mut never).is_err());
        }
        let view = state
            .run(&json!({"op":"detail"}), &[], &[], &mut |_| {
                Ok(json!({"op":"detail","rows":[row]}))
            })
            .unwrap();
        assert!(field(&view, "html").contains(r#"data-op="adDelegation""#));
        assert!(state
            .run(
                &json!({"op":"adDelegation","id":row["id"]}),
                &[],
                &[],
                &mut never
            )
            .is_err());
        let reply = json!({"id":row["id"],"owner":"S-1-5-18","counts":[[1,2],[0,4],[0,0]],
            "properties":[[1,0],[0,1]],"protected":true,"conditional":0,"scoped":0});
        let mut invalid = reply.clone();
        invalid["id"] = json!("autre");
        assert!(state
            .run(&action, &[], &[], &mut |_| Ok(invalid.clone()))
            .is_err());
        let view=state.run(&action,&[],&[],&mut |q|{
            assert_eq!(q,&json!({"action":"DirectoryDelegation","kind":"group","dn":row["dn"],"id":row["id"]}));
            Ok(reply.clone())
        }).unwrap();
        assert!(field(&view, "html").contains("S-1-5-18"));
        assert!(view.get("acl").is_none());
        assert!(!state
            .detail
            .as_ref()
            .unwrap()
            .to_string()
            .contains("S-1-5-18"));
        let refreshed = state
            .run(&json!({"op":"open"}), &[], &[], &mut never)
            .unwrap();
        assert!(!field(&refreshed, "html").contains("S-1-5-18"));
        let denied = state
            .run(&action, &[], &[], &mut |_| Err("Détail privé".into()))
            .unwrap();
        assert!(field(&denied, "html").contains("Délégation indisponible"));
        assert!(!denied.to_string().contains("Détail privé"));
    }

    #[test]
    fn operations_matrix_starts_collapsed_and_makes_no_grants() {
        let mut html = String::new();
        rights_panel(&mut html);
        assert!(html.starts_with(r#"<details class="card ad-rights">"#));
        assert!(!html.contains("<button") && !html.contains("data-op="));
        // Nombre repris par docs/COUVERTURE-ANNUAIRE.md.
        assert_eq!(html.matches("<tr data-key=").count(), 63);
        for needle in [
            "Droit à vérifier",
            "Postes distants",
            "adHealth adHealthLive",
            "adRetire leafDelete",
            r#"data-key="adFieldRead""#,
            "directoryEdit technicalEdit",
            "accountHarden",
            "Profil",
            "Transport",
            "changement",
            "réinitialisation",
            "RPC avec Kerberos",
            "LDAP signé et chiffré",
            "LAPS",
            "ne teste aucun accès",
        ] {
            assert!(html.contains(needle), "{needle}");
        }
    }
    #[test]
    fn attribute_hints_do_not_offer_changes_or_infer_password_reset_rights() {
        let mut html = String::new();
        field_rights(
            &mut html,
            &json!({"kind":"group","fieldRights":{"member":true,"description":false}}),
        );
        assert!(html.contains("Membres directs du groupe") && html.contains("Non signalée"));
        assert!(!html.contains("<button") && !html.contains("Expiration du compte"));
        html.clear();
        field_rights(&mut html, &json!({"kind":"user"}));
        assert!(html.contains("inconnus") && !html.contains("Non signalée"));
    }
}

fn account_card(row: &Value) -> bool {
    matches!(field(row, "kind"), "user" | "computer")
        && relation_in_scope(field(row, "dn"))
        && !field(row, "id").is_empty()
}

fn comparable(a: &Value, b: &Value) -> bool {
    account_card(a)
        && account_card(b)
        && a["kind"] == b["kind"]
        && !field(a, "id").eq_ignore_ascii_case(field(b, "id"))
        && field(a, "dn").to_lowercase() != field(b, "dn").to_lowercase()
}

impl State {
    pub(super) fn compare_nested(&mut self, input: &Value, query: &mut Read) -> Result<(), String> {
        let [Some(a), Some(b)] = &mut self.pair else {
            return Err(STALE.into());
        };
        if self.tab != "comparison"
            || input.as_object().map(|o| o.len()) != Some(1)
            || !comparable(a, b)
        {
            return Err(STALE.into());
        }
        a["nested"] = Value::Null;
        b["nested"] = Value::Null;
        self.primary_observations.forget(a);
        self.primary_observations.forget(b);
        let mut query = |request: &Value| {
            let mut request = request.clone();
            request["compare"] = json!(true);
            query(&request)
        };
        let left = groups::read_paths(a, "groups", &mut query)?;
        let right = groups::read_paths(b, "groups", &mut query)?;
        self.primary_observations.record(a, &left);
        self.primary_observations.record(b, &right);
        a["nested"] = left;
        b["nested"] = right;
        Ok(())
    }

    pub(super) fn explain_group(&mut self, input: &Value, query: &mut Read) -> Result<(), String> {
        let row = self.recovery_object().ok_or(STALE)?;
        let reverse = row["kind"] == "group" && relation_in_scope(field(&row, "dn"));
        let target_kind = if reverse {
            match field(input, "targetKind") {
                "user" => "user",
                "computer" => "computer",
                _ => return Err(STALE.into()),
            }
        } else if account_card(&row) {
            "group"
        } else {
            return Err(STALE.into());
        };
        let term = field(input, "lookup");
        if input.as_object().map(|o| o.len()) != Some(if reverse { 3 } else { 2 })
            || term.is_empty()
            || term.chars().count() > 128
            || term.chars().any(char::is_control)
        {
            return Err("Indiquez un nom exact ou un identifiant unique.".into());
        }
        let detail = self.detail.as_mut().ok_or(STALE)?;
        detail["nested"] = Value::Null;
        let reply = query(
            &json!({"action":"DirectoryBrowse","op":"list","base":"","kind":target_kind,
            "query":term,"prefix":false,"recursive":true}),
        )?;
        let (found, warning) = rows(reply, "list", "")?;
        if found.len() != 1
            || !warning.is_empty()
            || found[0]["kind"] != target_kind
            || !relation_in_scope(field(&found[0], "dn"))
            || field(&found[0], "id").eq_ignore_ascii_case(field(&row, "id"))
        {
            return Err("Appartenance indéterminée. Objet absent, ambigu ou inaccessible. Essayez son GUID dans le périmètre géré.".into());
        }
        let (member, group) = if reverse {
            (&found[0], &row)
        } else {
            (&row, &found[0])
        };
        self.primary_observations.forget(member);
        let mut reply = groups::read_paths_to(member, "groups", Some(group), query)?;
        self.primary_observations.record(member, &reply);
        reply["explain"] = json!({"id":group["id"],"dn":group["dn"],"member":member["dn"]});
        detail["nested"] = reply;
        Ok(())
    }
}

/// Un groupe cité ici n’a pas de bouton. Le clic droit copie son chemin.
fn group_mark(dn: &str) -> String {
    super::render::linked("group", "group", dn, None, None)
}

struct Link<'a> {
    dn: &'a str,
    role: &'static str,
    path: &'a [Value],
    marker: Marker,
}

impl Link<'_> {
    fn render(&self, out: &mut String) {
        let _ = write!(out, "<strong>{}</strong>", self.role);
        self.marker.render(out);
        if !self.path.is_empty() {
            let _ = write!(
                out,
                "<details><summary>Chemin · {} niveaux</summary><ol>",
                self.path.len()
            );
            for name in self.path.iter().filter_map(Value::as_str) {
                let _ = write!(out, r#"<li class="mono"{}>{}</li>"#, group_mark(name), e(name));
            }
            out.push_str("</ol></details>");
        }
    }
}

struct Memberships<'a> {
    by_id: BTreeMap<&'a str, Link<'a>>,
    unknown: bool,
}

impl<'a> Memberships<'a> {
    fn from_read(reply: &'a Value) -> Self {
        let mut by_id = BTreeMap::new();
        let primary = field(reply, "primary");
        let mut unknown =
            reply["partial"] != false || reply["limited"] == true || primary.is_empty();
        let verified = reply["verified"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|v| (field(v, "dn").to_lowercase(), v))
            .collect::<BTreeMap<_, _>>();
        let mut add = |dn: &'a str, role: &'static str, path: &'a [Value]| {
            if let Some(&group) = verified.get(&dn.to_lowercase()) {
                let id = field(group, "id");
                by_id.insert(
                    id,
                    Link {
                        dn,
                        role,
                        path,
                        marker: Marker::read(group),
                    },
                );
            } else {
                unknown = true;
            }
        };
        for name in reply["direct"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            add(name, "Direct", &[]);
        }
        if !primary.is_empty() {
            add(primary, "Principal", &[]);
        }
        for path in reply["paths"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_array)
        {
            if let Some(name) = path.last().and_then(Value::as_str) {
                let via_primary = path.first().and_then(Value::as_str) == Some(primary);
                add(
                    name,
                    if via_primary {
                        "Indirect via le groupe principal"
                    } else {
                        "Indirect"
                    },
                    path,
                );
            }
        }
        Self { by_id, unknown }
    }

    fn show(&self, out: &mut String, id: &str, expected_dn: &str) {
        if let Some(link) = self.by_id.get(id) {
            if link.dn.to_lowercase() == expected_dn.to_lowercase() {
                link.render(out);
            } else {
                out.push_str("Indéterminé · chemin modifié entre les lectures");
            }
        } else if self.unknown
            || self
                .by_id
                .values()
                .any(|link| link.dn.to_lowercase() == expected_dn.to_lowercase())
        {
            out.push_str("Indéterminé · lecture incomplète ou identité différente");
        } else {
            out.push_str("Aucun lien observé dans le périmètre");
        }
    }
}

/// Groupes reconnus par SID dans la lecture des groupes imbriqués, avec la nature
/// du lien. Le second membre dit si cette lecture est complète.
pub(super) fn recognized(row: &Value) -> (Vec<(&str, &'static str)>, bool) {
    if row["nested"]["key"] != "groups" {
        return (vec![], false);
    }
    let links = Memberships::from_read(&row["nested"]);
    let known = links.by_id.values().filter(|l| l.marker == Marker::KnownSid);
    (known.map(|l| (l.dn, l.role)).collect(), !links.unknown)
}

pub(super) fn summary(out: &mut String, row: &Value) {
    let reply = &row["nested"];
    let links = Memberships::from_read(reply);
    if let Some(target) = reply.get("explain") {
        let _ = write!(
            out,
            r#"<div class="note" role="status"><h4>Appartenance · {} → {}</h4><small>{}</small><br>"#,
            e(field(target, "member")),
            e(&relations::segment(field(target, "dn"))),
            formats::text(field(reply, "when"))
        );
        links.show(out, field(target, "id"), field(target, "dn"));
        if let Some(link) = links
            .by_id
            .get(field(target, "id"))
            .filter(|l| l.dn.eq_ignore_ascii_case(field(target, "dn")))
        {
            if matches!(link.role, "Principal" | "Indirect via le groupe principal") {
                out.push_str("<p>Le groupe principal est lié au compte par SID. Il ne peut pas être retiré comme membre direct.</p>");
            } else {
                out.push_str(if reply["chainConfirmed"] == true {
                    "<p>Le contrôleur confirme également ce lien par recherche transitive sur le compte.</p>"
                } else {
                    "<p>Confirmation transitive indisponible. Relisez le compte et le groupe avant de conclure.</p>"
                });
            }
        }
        out.push_str("</div>");
        if row["kind"] == "group" {
            return;
        }
    }
    if account_card(row) {
        if let Some(group) = links.by_id.values().find(|link| link.role == "Principal") {
            let _ = write!(
                out,
                "<div class=\"ad-primary\"{}><span>Groupe principal · </span>{}</div>",
                group_mark(group.dn),
                facts::named(group.dn)
            );
        } else {
            out.push_str("<p>Groupe principal indéterminé ou hors périmètre.</p>");
        }
    }
    markers::panel(out, row, &links);
}

pub(super) fn comparison(out: &mut String, a: &Value, b: &Value) {
    if !comparable(a, b) {
        out.push_str("<p>Pour les accès indirects, choisissez deux utilisateurs distincts ou deux postes distincts du périmètre actif.</p>");
        return;
    }
    out.push_str(r#"<div class="actions"><button class="outline" data-op="compareNested">Relire et comparer les appartenances</button></div><small>Relit les deux comptes et leurs groupes dans l’annuaire. Les fiches datées ci-dessus restent inchangées.</small>"#);
    if a["kind"] == "user" && b["kind"] == "user" {
        out.push_str(r#"<div class="actions ad-align-start"><button class="outline" data-op="alignPair">Aligner A sur B</button><small>Relit les deux comptes et ouvre le choix groupe par groupe. Ne modifie rien.</small></div>"#);
    }
    let (a, b) = (&a["nested"], &b["nested"]);
    if !a.is_object() || !b.is_object() {
        return;
    }
    comparison::render(out, a, b);
}
