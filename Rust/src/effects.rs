//! Ce qu’une écriture va changer, ce qu’elle ne touche pas et ce qu’elle a
//! laissé derrière elle. La page affiche ces textes et ces états sans les
//! deviner.
//!
//! Les deux listes ne décrivent que ce que WAPTEXT demande. Une conséquence qui
//! dépend du domaine, du poste ou d’un autre outil s’écrit avec « peut ».
use crate::string;
use serde_json::{json, Value};
use std::time::Duration;

type Result<T> = std::result::Result<T, String>;

/// Écritures d’annuaire soumises à une confirmation native.
pub(crate) const ACCOUNT: [&str; 21] = [
    "accountEnable",
    "accountUnlock",
    "groupAdd",
    "groupRemove",
    "userMove",
    "groupMove",
    "accountHarden",
    "accountEnforceExpiry",
    "directoryEdit",
    "accountDisable",
    "accountExpiry",
    "accountForceChange",
    "ouCreate",
    "ouDelete",
    "leafDelete",
    "recycleRestore",
    "groupCreate",
    "accountCreate",
    "groupDelete",
    "passwordChange",
    "passwordReset",
];
/// Commandes envoyées à un poste, avec la même confirmation.
pub(crate) const HOST: [&str; 13] = [
    "Move",
    "Rename",
    "Restart",
    "StartService",
    "RestartService",
    "ChangeService",
    "SessionMessage",
    "CloseSession",
    "PlanRestart",
    "CancelRestart",
    "RefreshPolicies",
    "SeriesRestart",
    "PurgeCache",
];
/// Écritures du serveur WAPT. Les trois premières ont leur propre fenêtre, les gestes
/// sur une seule fiche passent par la confirmation native.
pub(crate) const SERVER: [&str; 7] = [
    "DeployConfirm",
    "PermissionsApply",
    "ImagingConfirm",
    "wake",
    "wuaScan",
    "removeHost",
    "cancelTask",
];

#[derive(Debug, PartialEq)]
pub(crate) struct Notice {
    effects: Vec<String>,
    untouched: Vec<String>,
}
impl Notice {
    /// Joindre les deux listes et la durée restante à une demande de confirmation.
    pub(crate) fn join(self, prompt: &mut Value, left: Duration) {
        prompt["effects"] = json!(self.effects);
        prompt["untouched"] = json!(self.untouched);
        // Arrondi vers le bas. La page se ferme toujours avant le contrôleur.
        prompt["expires"] = json!(left.as_secs());
    }
}
fn notice<const A: usize, const B: usize>(effects: [&str; A], untouched: [&str; B]) -> Notice {
    let list = |texts: &[&str]| {
        let kept = texts.iter().filter(|t| !t.is_empty());
        kept.map(|t| (*t).to_owned()).collect()
    };
    Notice {
        effects: list(&effects),
        untouched: list(&untouched),
    }
}

const SESSIONS: &str = "WAPTEXT ne ferme aucune session ouverte.";
const FINAL: &str = "WAPTEXT ne pourra pas annuler cette suppression.";
const NO_RESTART: &str = "Aucun redémarrage de Windows n’est demandé.";

/// Les deux listes d’une écriture d’annuaire, d’après la demande que le
/// contrôleur a validée. Une opération inconnue interdit la confirmation.
pub(crate) fn account(request: &Value) -> Result<Notice> {
    let object = &request["object"];
    let value = string(&request["value"]);
    let cleared = request["clear"] == true;
    Ok(match string(&request["operation"]) {
        "accountEnable" => notice(
            [
                "Le compte redevient actif.",
                "Il peut de nouveau ouvrir une session, selon les règles du domaine.",
            ],
            [
                "Le mot de passe, les groupes et l’unité ne sont pas modifiés.",
                "Un verrouillage ou une date d’expiration n’est pas levé.",
            ],
        ),
        "accountUnlock" => notice(
            ["Le verrouillage du compte est levé."],
            [
                "Le mot de passe n’est pas modifié.",
                "Un compte désactivé ou expiré n’est pas rétabli.",
                "La cause du verrouillage n’est pas traitée.",
            ],
        ),
        "groupAdd" => notice(
            [
                "Le compte devient membre direct du groupe.",
                "Ses accès peuvent changer à sa prochaine ouverture de session.",
            ],
            [
                "Les autres membres et les droits du groupe ne sont pas modifiés.",
                SESSIONS,
            ],
        ),
        "groupRemove" => notice(
            [
                "Le compte n’est plus membre direct du groupe.",
                "Il peut perdre les accès donnés par ce groupe.",
            ],
            [
                "Une appartenance par un autre groupe n’est pas retirée.",
                "Les autres membres et les droits du groupe ne sont pas modifiés.",
                SESSIONS,
            ],
        ),
        "userMove" => {
            let renamed = !value.is_empty();
            notice(
                [
                    "Le compte passe dans l’unité affichée.",
                    if renamed {
                        "Son nom commun change en même temps."
                    } else {
                        ""
                    },
                    "Les règles et les droits de cette unité peuvent s’appliquer.",
                ],
                [
                    "L’identifiant, le mot de passe et les groupes ne sont pas modifiés.",
                    if renamed {
                        ""
                    } else {
                        "Le nom n’est pas modifié."
                    },
                ],
            )
        }
        "groupMove" => notice(
            [
                "Le groupe passe dans l’unité affichée.",
                "Les droits hérités de cette unité peuvent s’appliquer.",
            ],
            [
                "Le nom, le type et les membres du groupe ne sont pas modifiés.",
                "Aucun compte membre n’est déplacé.",
            ],
        ),
        "accountHarden" => {
            let mut text = notice(
                [],
                [
                    "Les autres options du compte ne sont pas modifiées.",
                    "Le mot de passe n’est pas remplacé.",
                ],
            );
            text.effects = crate::directory::account_edit::corrections(value)?
                .iter()
                .map(|label| format!("{label}."))
                .collect();
            text
        }
        "accountEnforceExpiry" => notice(
            [
                "Le mot de passe suit de nouveau la durée fixée par le domaine.",
                "S’il est ancien, son changement peut être demandé tout de suite.",
            ],
            [
                "Le mot de passe actuel n’est pas remplacé.",
                "Les autres options du compte ne sont pas modifiées.",
            ],
        ),
        "directoryEdit" => {
            let label = crate::directory::account_edit::label(string(&request["field"]))
                .ok_or(UNKNOWN)?;
            let change = if cleared {
                format!("Le champ « {label} » est effacé.")
            } else {
                format!("Le champ « {label} » prend la valeur affichée.")
            };
            notice(
                [change.as_str()],
                ["Les autres champs de la fiche ne sont pas modifiés."],
            )
        }
        "accountDisable" => notice(
            [
                "Le compte est désactivé.",
                "Ses nouvelles connexions et ses services peuvent être refusés.",
            ],
            [
                "Le compte n’est pas supprimé.",
                "Le mot de passe, les groupes et l’unité ne sont pas modifiés.",
                SESSIONS,
            ],
        ),
        "accountExpiry" => {
            let untouched = [
                "Le compte n’est ni désactivé ni réactivé.",
                "Le mot de passe et les groupes ne sont pas modifiés.",
            ];
            if cleared {
                notice(
                    [
                        "La date d’expiration du compte est retirée.",
                        "Un compte expiré peut redevenir utilisable.",
                    ],
                    untouched,
                )
            } else {
                let day = day(value).ok_or(UNKNOWN)?;
                notice(
                    [
                        format!("Le dernier jour d’accès devient le {day} (UTC).").as_str(),
                        "Ensuite, les connexions peuvent être refusées.",
                    ],
                    untouched,
                )
            }
        }
        "accountForceChange" => notice(
            [
                "Un nouveau mot de passe est demandé à la prochaine ouverture de session.",
                "D’ici là, des accès distants et des services peuvent être refusés.",
            ],
            [
                "Le mot de passe actuel n’est pas remplacé.",
                "Le compte n’est ni désactivé ni déverrouillé.",
            ],
        ),
        "ouCreate" => notice(
            [
                "Une unité vide est créée à l’endroit affiché.",
                "Les règles et les droits de l’unité parente peuvent s’y appliquer.",
            ],
            [
                "Aucun compte, poste ou groupe n’y est placé.",
                "Aucune autorisation n’est modifiée. La protection est relue, pas ajoutée.",
            ],
        ),
        "ouDelete" => notice(
            [
                "L’unité affichée est supprimée définitivement.",
                "Si elle n’est plus vide, la suppression est refusée.",
            ],
            [
                "L’unité parente et les autres objets ne sont pas supprimés.",
                FINAL,
            ],
        ),
        "leafDelete" => match string(&object["kind"]) {
            "ou" => notice(
                [
                    "L’unité vide affichée est supprimée définitivement.",
                    "Si elle n’est plus vide, la suppression est refusée.",
                ],
                ["Aucun autre objet n’est supprimé.", FINAL],
            ),
            "computer" => notice(
                [
                    "Le compte du poste est supprimé définitivement dans l’annuaire.",
                    "Son identité et les droits associés sont perdus.",
                ],
                [
                    "Aucun autre objet n’est supprimé.",
                    "La fiche du poste dans WAPT n’est pas retirée.",
                    FINAL,
                ],
            ),
            "user" => notice(
                [
                    "Le compte affiché est supprimé définitivement.",
                    "Son identité et les droits associés sont perdus.",
                ],
                ["Aucun autre objet n’est supprimé.", FINAL],
            ),
            _ => return Err(UNKNOWN.into()),
        },
        "recycleRestore" => {
            let brought = match string(&object["kind"]) {
                "ou" => "Elle revient vide.",
                "group" => "Ses membres et ses appartenances d’avant reviennent avec lui.",
                "user" | "computer" => "Ses groupes et donc ses accès d’avant reviennent avec lui.",
                _ => return Err(UNKNOWN.into()),
            };
            notice(
                ["L’objet affiché quitte la corbeille et reprend son identité d’origine.", brought],
                [
                    "Aucun autre objet supprimé n’est restauré.",
                    "Un objet créé depuis avec le même nom n’est ni modifié ni remplacé.",
                ],
            )
        }
        "accountCreate" => notice(
            [
                "Un compte désactivé est créé dans l’unité affichée.",
                "Les valeurs du modèle affichées dans l’aperçu sont copiées.",
            ],
            ["Aucun mot de passe n’est défini.", "Aucun groupe n’est ajouté."],
        ),
        "groupCreate" => notice(
            ["Un groupe vide est créé dans l’unité affichée."],
            ["Aucun membre n’est ajouté.", "Aucun accès n’est donné."],
        ),
        "groupDelete" => notice(
            [
                "Le groupe est supprimé définitivement.",
                "Les accès qui reposent sur lui peuvent cesser.",
            ],
            [
                "Aucun compte et aucun autre groupe n’est supprimé.",
                FINAL,
            ],
        ),
        op @ ("passwordChange" | "passwordReset") => notice(
            [
                "Une fenêtre Windows s’ouvre pour saisir le mot de passe.",
                "Après validation, l’ancien mot de passe est remplacé.",
                if op == "passwordReset" {
                    "Un changement peut être exigé à la prochaine ouverture de session."
                } else {
                    ""
                },
            ],
            [
                "Aucune modification ne part avant la validation de cette fenêtre.",
                "WAPTEXT n’enregistre pas le mot de passe.",
                "Le compte n’est ni déverrouillé ni réactivé.",
            ],
        ),
        _ => return Err(UNKNOWN.into()),
    })
}
const UNKNOWN: &str = "Effet de cette opération inconnu. Confirmation refusée.";

pub(crate) fn day(value: &str) -> Option<String> {
    let mut parts = value.split('-');
    let (y, m, d) = (parts.next()?, parts.next()?, parts.next()?);
    (parts.next().is_none() && value.len() == 10).then(|| format!("{d}/{m}/{y}"))
}

/// Les deux listes d’une commande envoyée à un poste. `movement` indique si le
/// plan de renommage prévoit aussi un déplacement.
pub(crate) fn host(request: &Value, movement: bool) -> Result<Notice> {
    let yes = |key: &str| request[key] == true;
    Ok(match string(&request["action"]) {
        "Move" => notice(
            [
                "Le compte du poste passe dans l’unité affichée.",
                "Les règles et les droits de cette unité peuvent s’appliquer au poste.",
            ],
            [
                "Le poste n’est pas renommé.",
                "Les groupes du poste ne sont pas modifiés.",
                NO_RESTART,
            ],
        ),
        "Rename" => notice(
            [
                "Le nom du poste change dans Windows et dans l’annuaire.",
                "Windows utilise le nouveau nom après le redémarrage du poste.",
                if movement {
                    "Une fois ce nom vérifié, le poste passe dans l’unité affichée."
                } else {
                    ""
                },
            ],
            [
                NO_RESTART,
                if movement {
                    ""
                } else {
                    "Le poste ne change pas d’unité."
                },
            ],
        ),
        "Restart" => notice(
            [
                "Windows redémarre sans attendre la fermeture des programmes.",
                "Un travail non enregistré peut être perdu.",
                if yes("follow") {
                    "Le retour du poste sur le réseau est suivi."
                } else {
                    ""
                },
            ],
            [
                "La demande ne part qu’une fois, même sans réponse du poste.",
                if yes("follow") {
                    ""
                } else {
                    "Le retour du poste n’est pas vérifié."
                },
                "Aucun autre poste n’est redémarré.",
            ],
        ),
        "StartService" => notice(
            [
                "Le service WAPT est démarré sur le poste.",
                "Des installations en attente peuvent reprendre.",
            ],
            [NO_RESTART, START_MODE],
        ),
        "RestartService" => notice(
            [
                "Le service WAPT est arrêté, puis relancé.",
                "Une installation en cours peut être interrompue.",
                if yes("repair") {
                    "La file WAPT est relue juste avant l’arrêt du service."
                } else {
                    ""
                },
            ],
            [NO_RESTART, START_MODE],
        ),
        "ChangeService" if request["service"] == "WindowsUpdate" => notice(
            [
                "Les trois services de Windows Update sont relancés un par un.",
                "Un service arrêté au repos reste arrêté.",
                "La série s’arrête au premier échec.",
            ],
            [
                "Aucune recherche ni installation de mise à jour n’est demandée.",
                NO_RESTART,
                START_MODE,
            ],
        ),
        "ChangeService" => notice(
            [
                match string(&request["step"]) {
                    "start" => "Le service est démarré sur le poste.",
                    "stop" => "Le service est arrêté et le reste jusqu’à son prochain démarrage.",
                    "restart" => "Le service est arrêté, puis relancé.",
                    _ => return Err(UNKNOWN.into()),
                },
                match (string(&request["step"]), string(&request["service"])) {
                    ("start", _) => "",
                    (_, "Spooler") => "Les impressions en cours peuvent s’interrompre.",
                    _ => "Un travail en cours dans ce service peut s’interrompre.",
                },
            ],
            ["Les autres services ne reçoivent aucune demande.", NO_RESTART, START_MODE],
        ),
        "SessionMessage" => notice(
            [
                "Windows affiche ce message dans la session choisie.",
                "Le titre est « Message du service informatique ».",
            ],
            [
                "Les autres sessions ne reçoivent rien.",
                "La lecture du message n’est pas confirmée.",
                SESSIONS,
            ],
        ),
        "CloseSession" => notice(
            [
                "Windows ferme cette session et ses programmes.",
                "Un travail non enregistré est perdu.",
            ],
            ["Les autres sessions du poste restent ouvertes.", NO_RESTART],
        ),
        "PlanRestart" => notice(
            [
                "Windows affiche le message et le délai aux personnes connectées.",
                "Le poste redémarre à la fin du délai, même si WAPTEXT est fermé.",
                if yes("force") {
                    "Les programmes encore ouverts sont fermés sans enregistrement."
                } else {
                    "Un programme resté ouvert peut empêcher le redémarrage."
                },
            ],
            [
                "Rien ne redémarre avant la fin du délai.",
                "Le bouton Annuler reste disponible pendant tout le délai.",
                "Aucun autre poste n’est redémarré.",
            ],
        ),
        "CancelRestart" => notice(
            [
                "Le redémarrage en attente sur ce poste est annulé.",
                "Un arrêt prévu par un autre outil peut aussi être annulé.",
            ],
            [
                "Un redémarrage déjà commencé n’est pas interrompu.",
                SESSIONS,
            ],
        ),
        "RefreshPolicies" => notice(
            [
                "Le poste relit ses stratégies d’ordinateur dans l’annuaire.",
                "Un réglage modifié dans l’annuaire peut s’appliquer aussitôt.",
            ],
            [
                "Les réglages déjà appliqués ne sont pas forcés de nouveau.",
                "La demande ne part qu’une fois, même sans résultat visible.",
                NO_RESTART,
            ],
        ),
        "SeriesRestart" => {
            let seen = |state: &str| request["targets"].as_array().into_iter().flatten().any(|t| t["seen"] == state);
            notice(
                [
                    "Le service est relancé sur ces postes, un par un, puis relu.",
                    if seen("Stopped") { "Là où il est arrêté, il est seulement démarré." } else { "" },
                    "La série s’arrête au premier échec.",
                    if seen("Running") { "Un travail en cours dans ce service peut s’interrompre." } else { "" },
                ],
                [
                    "Un poste dont l’état a changé depuis l’aperçu n’est pas touché.",
                    "Les postes écartés ne reçoivent rien.",
                    NO_RESTART,
                    START_MODE,
                ],
            )
        }
        "PurgeCache" => notice(
            [
                "Les paquets .wapt du dossier affiché sont supprimés, un par un.",
                "L’agent peut les télécharger de nouveau en cas de besoin.",
                "Le vidage s’arrête au premier échec.",
            ],
            [
                "Les logiciels installés ne sont pas retirés.",
                "Les autres fichiers et les liens du dossier ne sont pas touchés.",
                NO_RESTART,
            ],
        ),
        _ => return Err(UNKNOWN.into()),
    })
}
const START_MODE: &str = "Le mode de démarrage du service n’est pas modifié.";
const ONCE: &str = "Aucune demande n’est renvoyée toute seule.";

/// Les deux listes d’un geste demandé au serveur WAPT pour une seule fiche.
pub(crate) fn gesture(op: &str) -> Result<Notice> {
    Ok(match op {
        "wake" => notice(
            [
                "Le serveur WAPT envoie un signal de réveil aux adresses affichées.",
                "Un poste éteint peut démarrer, selon son BIOS et son réseau.",
            ],
            ["Un poste déjà allumé ne redémarre pas.", ONCE],
        ),
        "wuaScan" => notice(
            [
                "L’agent du poste cherche les correctifs Windows disponibles.",
                "La recherche peut ralentir le poste quelques minutes.",
            ],
            [
                "WAPTEXT ne demande ni téléchargement ni installation de correctif.",
                NO_RESTART,
                ONCE,
            ],
        ),
        "cancelTask" => notice(
            [
                "L’agent arrête cette tâche et les programmes qu’elle a lancés.",
                "Un paquet interrompu en cours d’installation peut rester incomplet.",
                "Votre certificat personnel signe la demande.",
            ],
            ["Les autres tâches de la file continuent.", "Rien n’est désinstallé sur le poste.", ONCE],
        ),
        "removeHost" => notice(
            [
                "La fiche et son inventaire sont effacés du serveur WAPT.",
                "Le certificat du poste peut être révoqué par le serveur.",
                "S’il revient, le poste peut devoir s’enregistrer de nouveau.",
            ],
            [
                "L’objet du poste dans l’annuaire n’est pas touché.",
                "Le paquet propre au poste reste au dépôt.",
                "Rien n’est désinstallé sur le poste.",
                FINAL,
            ],
        ),
        _ => return Err(UNKNOWN.into()),
    })
}

pub(crate) fn amount(n: u64) -> String {
    match n {
        0..=999 => n.to_string(),
        _ => format!("{}\u{202f}{:03}", n / 1000, n % 1000),
    }
}
fn posts(count: u64) -> String {
    format!("{} poste{}", amount(count), if count > 1 { "s" } else { "" })
}

/// Les deux listes d’un envoi signé par le client WAPT. Le plan vient du
/// contrôleur, jamais du formulaire.
pub(crate) fn deployment(plan: &Value, campaign: bool) -> Result<Notice> {
    let count = plan["count"].as_u64().filter(|n| *n > 0).ok_or(UNKNOWN)?;
    let package = string(&plan["package"]);
    let request = match string(&plan["op"]) {
        "install" => format!("l’installation du paquet {package}"),
        "remove" => format!("la désinstallation du paquet {package}"),
        "auditPackage" => format!("l’audit du paquet {package}"),
        "audit" => "un audit".into(),
        "update" => "l’actualisation de l’index".into(),
        "upgrade" => "les mises à niveau attendues".into(),
        _ => return Err(UNKNOWN.into()),
    };
    Ok(notice(
        [
            format!("Le client WAPT demande {request} à {}.", posts(count)).as_str(),
            if count > 1 {
                "Les demandes partent une par une, après contrôle de chaque fiche."
            } else {
                "La fiche du poste est contrôlée juste avant l’envoi."
            },
            if count > 1 {
                "L’envoi s’arrête à la première réponse non confirmée."
            } else {
                ""
            },
        ],
        [
            ONCE,
            "Les autres postes ne reçoivent rien.",
            if count > 1 {
                "Arrêter l’envoi ne retire pas les demandes déjà parties."
            } else {
                ""
            },
            if campaign {
                "L’étape suivante ne part pas toute seule."
            } else {
                ""
            },
        ],
    ))
}

/// Retour à la version d’avant. `lines` nomme chaque poste, sa version et ce qui l’attend.
pub(crate) fn rollback(plan: &Value, lines: &[Value]) -> Result<Notice> {
    let count = plan["count"].as_u64().filter(|n| *n > 0).ok_or(UNKNOWN)?;
    let (package, remove) = (string(&plan["package"]), plan["op"] == "remove");
    let again = lines.iter().filter(|l| l["again"] == true).count() as u64;
    // Le paquet du poste, son unité ou son profil le redemande.
    let wanted = match again {
        0 => String::new(),
        n => format!("Sur {}, un paquet de poste, d’unité ou de profil le demande : WAPT peut le réinstaller seul.", posts(n)),
    };
    let reinstall = lines.iter().any(|l| l["before"].as_str().is_some_and(|v| !v.is_empty()));
    Ok(notice(
        [
            format!("Le client WAPT demande {} du paquet {package} à {}.", if remove { "la désinstallation" } else { "la réinstallation" }, posts(count)).as_str(),
            if remove && reinstall { "Le logiciel manque sur le poste jusqu’à sa réinstallation, à préparer ensuite." } else { "" },
            if remove { "" } else { "WAPT installe la version la plus récente du dépôt : c’est la version d’avant." },
            wanted.as_str(),
            "Les demandes partent une par une et s’arrêtent à la première réponse non confirmée.",
        ],
        [
            ONCE,
            "Aucun autre paquet n’est retiré, aucun autre poste ne reçoit rien.",
            if remove { "La réinstallation ne part pas toute seule." } else { "" },
        ],
    ))
}

/// Les deux listes d’une modification de droits sur le serveur WAPT.
pub(crate) fn rights() -> Notice {
    notice(
        [
            "Les droits du compte prennent les valeurs affichées.",
            "Le compte est relu juste avant l’enregistrement, puis après.",
        ],
        [
            "Les droits des autres comptes ne sont pas modifiés.",
            "Un droit hérité n’est pas retiré et peut encore donner accès.",
        ],
    )
}

/// Les deux listes d’une demande WADS. Sans configuration, l’attente est
/// retirée. `missing` compte les fiches à créer.
pub(crate) fn imaging(count: usize, missing: usize, config: Option<&str>) -> Notice {
    let posts = posts(count as u64);
    let Some(config) = config else {
        return notice(
            [format!("L’attente de réinstallation est retirée pour {posts}.").as_str()],
            [
                "Une réinstallation déjà démarrée n’est pas arrêtée.",
                "Les fiches WADS et leur configuration sont conservées.",
            ],
        );
    };
    let created = match missing {
        0 => String::new(),
        1 => "WAPTEXT crée la fiche WADS manquante.".into(),
        n => format!("WAPTEXT crée les {} fiches WADS manquantes.", amount(n as u64)),
    };
    notice(
        [
            format!("WADS met {posts} en attente de réinstallation avec « {config} ».").as_str(),
            created.as_str(),
            "Le prochain démarrage PXE ou WinPE peut effacer les disques et remplacer le système.",
        ],
        [
            NO_RESTART,
            "Les autres réglages des fiches existantes sont conservés.",
            ONCE,
        ],
    )
}

/// Ce qu’une écriture a laissé derrière elle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Effect {
    /// Aucune demande n’est partie.
    None,
    /// La demande est partie et le service l’a refusée sans rien changer.
    Refused,
    /// Une première partie est faite, pas la suite.
    Partial,
    /// La demande est partie. Son résultat reste à vérifier.
    Uncertain,
}
impl Effect {
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Refused => "refused",
            Self::Partial => "partial",
            Self::Uncertain => "uncertain",
        }
    }
}

/// Demandes comptées depuis le début de l’écriture en cours.
#[derive(Clone, Copy)]
struct Trace {
    armed: bool,
    sent: u32,
    open: u32,
    done: u32,
}
impl Trace {
    const IDLE: Self = Self {
        armed: false,
        sent: 0,
        open: 0,
        done: 0,
    };
}
// Une écriture change de fil quand elle emprunte un autre compte Windows. Le
// compte des envois est donc commun au programme. Chaque essai garde le sien.
#[cfg(not(test))]
fn trace<T>(act: impl FnOnce(&mut Trace) -> T) -> T {
    static CURRENT: std::sync::Mutex<Trace> = std::sync::Mutex::new(Trace::IDLE);
    act(&mut CURRENT.lock().unwrap_or_else(|e| e.into_inner()))
}
#[cfg(test)]
fn trace<T>(act: impl FnOnce(&mut Trace) -> T) -> T {
    thread_local! { static CURRENT: std::cell::RefCell<Trace> = const { std::cell::RefCell::new(Trace::IDLE) }; }
    CURRENT.with_borrow_mut(act)
}

/// Suivi d’une écriture, de la confirmation à la réponse.
pub(crate) struct Watch(bool);
/// Commencer le suivi. Une écriture déjà suivie garde ses comptes.
pub(crate) fn watch() -> Watch {
    Watch(trace(|t| {
        let first = !t.armed;
        if first {
            *t = Trace {
                armed: true,
                ..Trace::IDLE
            };
        }
        first
    }))
}
impl Drop for Watch {
    fn drop(&mut self) {
        if self.0 {
            trace(|t| *t = Trace::IDLE);
        }
    }
}

/// À appeler juste avant chaque envoi à l’annuaire, à Windows ou à WAPT.
pub(crate) fn sending() {
    trace(|t| {
        t.sent += 1;
        t.open += 1;
    });
}
/// Le service a répondu par un refus explicite. Rien n’a changé.
pub(crate) fn refused() {
    trace(|t| t.open = t.open.saturating_sub(1));
}
/// Le dernier envoi a produit son effet et une autre étape doit suivre.
pub(crate) fn confirmed() {
    trace(|t| {
        t.open = t.open.saturating_sub(1);
        t.done += 1;
    });
}
/// Un poste d’une série : son propre état, sans perdre le compte de la série.
pub(crate) fn apart<T>(act: impl FnOnce() -> T) -> (T, Effect) {
    let before = trace(|t| std::mem::replace(t, Trace { armed: t.armed, ..Trace::IDLE }));
    let out = act();
    let own = left();
    trace(|t| {
        t.sent += before.sent;
        t.open += before.open;
        t.done += before.done;
    });
    (out, own)
}
/// État présent. Hors de tout suivi, le doute l’emporte.
pub(crate) fn left() -> Effect {
    trace(|t| match t {
        Trace { armed: false, .. } => Effect::Uncertain,
        Trace { done: 1.., .. } => Effect::Partial,
        Trace { open: 1.., .. } => Effect::Uncertain,
        Trace { sent: 1.., .. } => Effect::Refused,
        _ => Effect::None,
    })
}

/// Opérations dont le résultat doit dire ce qui est parti.
pub(crate) fn writes(request: &Value) -> bool {
    match string(&request["action"]) {
        "Studio" => {
            request["module"] == "Annuaire" && ACCOUNT.contains(&string(&request["form"]["op"]))
        }
        "Admin" => SERVER.contains(&string(&request["op"])),
        action => HOST.contains(&action),
    }
}

/// Lire le résultat d’une écriture suivie. Une réussite vérifiée ne porte
/// aucun état.
pub(crate) fn outcome(result: &Result<Value>) -> Option<Effect> {
    let left = left();
    match result {
        Err(_) => Some(left),
        // Une série incomplète répond « ok » : chaque poste a sa ligne. L’état vient des envois.
        Ok(d) if d["cancelled"] == true || d["incomplete"] == true => Some(left),
        // Les pilotes d’annuaire ne rendent un refus que si rien n’a changé.
        Ok(d) if d["failed"] == true => Some(match left {
            Effect::None => Effect::None,
            _ => Effect::Refused,
        }),
        Ok(d) if d["Confirmed"] == true && d["Partial"] == true => Some(Effect::Partial),
        Ok(d) if d["Confirmed"] == false || d["verified"] == false => Some(Effect::Uncertain),
        Ok(_) => None,
    }
}
/// Ajouter l’état à une réponse déjà formée. Les autres champs ne changent pas.
pub(crate) fn stamp(reply: String, effect: Option<Effect>) -> String {
    let Some(effect) = effect else { return reply };
    match serde_json::from_str::<Value>(&reply) {
        Ok(mut v) => {
            v["effect"] = json!(effect.key());
            v.to_string()
        }
        Err(_) => reply,
    }
}

/// Prochaine action utile, déduite des messages fermés du contrôleur. La page
/// choisit le bouton. Sans correspondance, elle n’en propose aucun.
pub(crate) fn next(reason: &str) -> Option<&'static str> {
    const FAMILIES: [(&str, &[&str]); 6] = [
        ("feature", &["désactivée dans la configuration"]),
        ("connect", &["Reconnectez-vous", "Connectez-vous"]),
        ("plan", &["Relancez la recherche avant de confirmer"]),
        (
            "account",
            &[
                "dans Comptes",
                "Vérifiez le compte et l’accès au domaine",
                "Vérifiez le compte Windows",
            ],
        ),
        (
            "reload",
            &[
                "Actualisez le parc",
                "Actualisez le relevé",
                "Actualisez Postes",
                "Le parc a changé",
                "Le relevé WAPT a changé",
                "L’inventaire a changé",
                "Relisez le parc",
            ],
        ),
        (
            "read",
            &[
                "Relisez la fiche",
                "Relisez-la avant",
                "Relisez le compte",
                "Relisez les deux fiches",
            ],
        ),
    ];
    FAMILIES
        .iter()
        .find(|(_, parts)| parts.iter().any(|part| reason.contains(part)))
        .map(|(family, _)| *family)
}

#[cfg(test)]
mod tests;
