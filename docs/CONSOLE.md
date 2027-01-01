# Travailler dans la console

Cette page décrit ce qui est commun à toutes les vues : les lectures en tâche de fond, la reprise après une coupure, la barre du bas, les confirmations, la lecture seule et le masquage de l’écran. La connexion au serveur est décrite dans [Configuration](CONFIGURATION.md#connexion-en-trois-étapes), les reçus d’envoi dans [Campagnes](CAMPAGNES.md#un-reçu-pour-chaque-envoi-direct) et le journal dans [Suivi et requêtes](SUIVI-REQUETES.md#journal-des-interventions).

## Travailler pendant une lecture

Une lecture ne fige plus la fenêtre. Pendant que le parc se recharge, vous pouvez changer de vue, chercher, trier, cocher, ouvrir une fiche ou lancer une autre lecture.

- **Seule la vue qui attend le résultat est en pause.** Une recherche dans l’annuaire met en pause l’écran Annuaire. Un contrôle du poste met en pause sa page. Le bilan Windows met en pause son onglet, et le tableau de bord reste libre à côté. Une lecture WAPT ne met rien en pause.
- **Le résultat rejoint la vue qui l’a demandé.** Si une autre vue est affichée, elle ne change pas. Le message donne le nom de la lecture et un bouton **Ouvrir**. Le curseur ne bouge pas.
- **Un échec ne vide plus l’écran.** Le parc, la sélection, la liste, la fiche ou le résultat déjà affichés restent en place. Le message dit ce qui a échoué.
- **Un résultat qui ne correspond plus est écarté.** Vous avez changé de poste ou de liste pendant la lecture : le message le dit et rien ne se mélange.
- **La même demande faite deux fois interroge le serveur une seule fois.**

### Un nouveau relevé attend le bon moment

Le relevé du parc est lu à part. L’ancien reste valable jusqu’au remplacement. Si rien n’est en cours, le nouveau s’affiche tout de suite, avec la même page de liste, la même hauteur et le même curseur.

Sinon la barre d’état affiche **Nouveau relevé prêt**, la raison de l’attente et le bouton **Afficher**.

| Raison affichée | Ce qui libère le relevé |
| --- | --- |
| Des postes sont cochés. | Décocher ou envoyer |
| Un groupe de postes est ouvert. | Revenir au parc complet ou changer de vue |
| Des sélections nommées seraient perdues. | Oublier ces ensembles dans Lots et vagues |
| Un groupe est coché dans les graphiques. | Retirer le filtre |
| Une saisie n’est pas envoyée. Un aperçu attend votre décision. | Envoyer, annuler ou changer de vue |
| Un tableau, des autorisations, une campagne ou un envoi en cours | Terminer ou annuler ce travail |
| La liste, le matériel, la fiche ou l’inventaire d’un poste est affiché. | Changer de vue |
| Un résultat attend votre lecture. | Ouvrir la vue indiquée |
| Une fenêtre attend votre réponse. Une opération est en cours. Lecture en cours. | Rien à faire, l’affichage suit |

- **Actualiser** à la main remplace le travail visible au moment du clic, comme avant. Une case cochée ou une saisie commencée après le clic est respectée.
- **Afficher** remplace le travail en cours. Une question ouverte, une opération ou une lecture de l’annuaire gardent la priorité. Le relevé s’affiche ensuite.
- L’actualisation automatique ne renonce plus quand un travail est en cours. Elle prépare son relevé et attend.

### Combien de lectures à la fois

Trois lectures WAPT, une lecture de l’annuaire et quatre contrôles de postes avancent ensemble. La suivante attend et la console dit pourquoi, par exemple « En attente. Trois lectures WAPT sont déjà en cours. » Chaque lecture a son bouton **Arrêter** dans la barre d’état. Les autres continuent.

### Ce qui reste seul et dans l’ordre

Connexion et déconnexion, comptes, écritures dans l’annuaire, renommage, déplacement, services, redémarrage, déploiements, droits, réglages, et les commandes qui ouvrent une boîte de fichiers ou l’Explorateur. Une seule de ces opérations avance à la fois. Une confirmation affichée garde la priorité : aucune autre écriture ne part et aucun relevé ne change sous elle.

Se déconnecter ou changer de compte arrête les lectures. Leur résultat est jeté, même s’il arrive plus tard. Une session expirée (réponse 401) ou un profil modifié ferme la session, sans vider l’écran : voir [Après une coupure](#après-une-coupure). Un délai dépassé ou un refus ne la ferme pas.

## Après une coupure

Une session expirée ou une actualisation ratée ne vide plus la console. Les postes, les filtres et les cases cochées restent en place. Un bandeau jaune, commun à toutes les vues, dit « Relevé périmé », la date et l’effectif du relevé, la cause et l’heure de l’échec.

- **Relire** recharge le parc. Après une session expirée, le bouton devient **Se reconnecter**.
- **Ouvrir le diagnostic** mène au journal de connexion.
- **Fermer le relevé** vide l’écran, quand la session est perdue. Rien ne change sur le serveur.

Tant que le parc n’est pas relu, tout ce qui part du relevé attend : déploiement, vagues, campagne, renommage, redémarrage, service, WADS, droits. Les boutons sont grisés avec la raison et le moteur refuse la demande, même par un raccourci. L’annuaire, le partage C$, le cache, les journaux et les réglages continuent, car ils ne dépendent pas de ce relevé.

Si le serveur demande d’attendre, un compte à rebours bloque **Relire** jusqu’à la fin du délai. Aucune lecture ne part avant. Rien ne repart tout seul ensuite. Au clavier, **Relire** reprend sa place après un échec ou une attente.

Une requête WAPT, un widget ou un suivi en échec garde son dernier résultat. La cause, l’heure et le bouton **Relire** s’affichent à sa place. L’actualisation automatique attend aussi.

Se reconnecter avec le même compte garde l’écran. Un autre compte ou un autre serveur le vide d’abord.

### Retrouver ses postes cochés

Un nouveau relevé efface toujours les cases. Un bandeau dans Postes et dans Lots et vagues dit alors ce qu’il retrouve : « 5 postes cochés avant l’actualisation : 2 retrouvés, 1 en double, 1 à vérifier, 1 absent. »

- **Recocher les 2** ne coche que les postes sûrs : identifiant WAPT valide et unique avant et après, et même nom.
- **Voir les 3 autres** les liste avec la raison. **Copier la liste** les met dans le presse-papiers.
- **Ignorer** repart d’une sélection vide.

Un poste renommé ou réinstallé est « à vérifier » : son identifiant peut désigner un clone. Un groupe ouvert depuis une autre vue ne se rouvre pas seul. Sa carte le propose, et le bandeau compte les postes qui lui manquent.

### Reprendre la dernière vue

Au lancement, une carte peut proposer « Reprendre : Postes » avec la date, la recherche, les filtres, le tri, la ligne et les menus dépliés.

- **Reprendre** ouvre la vue. Sans relevé, la connexion s’ouvre et les filtres reviennent avec le parc.
- **Non merci** efface la vue gardée.
- Ouvrir une autre vue ou filtrer répond aussi à la question. Faire défiler, non.

Rien ne s’ouvre avant le clic. Une cible, des cases cochées, un groupe ouvert, une saisie ou une confirmation ne sont jamais retenus. Une vue ou une fonction désactivées ne sont pas proposées.

Postes retient sa recherche, ses filtres et son tri. Le Tableau de bord et la Supervision retiennent leurs filtres communs. Les autres vues ne retiennent que leur ouverture et la hauteur de page. Celles qui portent sur un poste, un lot ou un compte ne sont pas retenues : la vue d’avant reste proposée.

La vue reste 30 jours, chiffrée dans le profil Windows. Elle ne va pas dans la configuration portable.

## Consulter le parc sans serveur

Après un relevé complet, une carte demande « Garder ce relevé sur ce PC ? ». **Garder 7 jours** ou **Non merci** : la question ne revient pas. Rien n’est gardé sans ce clic.

Quand une connexion reste sans réponse, la fenêtre de connexion et les vues vides proposent **Ouvrir le relevé conservé**, avec sa date et son effectif. Les postes s’affichent sous un bandeau bleu « Relevé du … Consultation seule. ». Recherche, filtres, tableaux et exports fonctionnent. Toute modification attend une connexion.

L’offre n’apparaît que pour le même serveur et le même compte, dans deux cas : le serveur est muet ou en panne, ou la connexion Windows échoue avant de lui parler, par exemple hors du réseau du domaine. Un compte refusé par le serveur, un accès interdit ou une limite de demandes ne l’affichent pas.

Un relevé partiel ou périmé n’est jamais gardé. Le dernier relevé d’un jour précédent reste à côté du dernier, pour comparer d’un jour à l’autre.

**Configuration → Réglages et transferts → Données locales de ce profil** montre ce qui est gardé, sa date et sa taille. Pour le relevé complet, choisissez de ne rien garder ou de le conserver 1, 7 ou 30 jours. Un relevé plus ancien n’est plus proposé. Il s’efface au relevé complet suivant, à la prochaine connexion sans réponse ou à l’ouverture de ce volet. **Effacer relevés, notes et fichiers gardés** agit après confirmation pour tous les serveurs et tous les comptes de la session Windows. Les reçus, le journal des interventions et le profil du générateur restent en place.

**Depuis hier** utilise un relevé complet d’un jour précédent. Les [résumés de Tendances](SUIVRE-ET-PRESENTER.md#choisir-ce-qui-reste-sur-le-pc) ont leur propre réglage de conservation, avec un choix de 30, 90 ou 365 jours. Ils contiennent les effectifs, les noms et les codes des sites, sans les fiches des postes.

Le relevé contient les noms des postes, leurs adresses et les comptes observés. Windows le chiffre pour votre compte. Une autre personne connectée à ce PC ne peut pas l’ouvrir, un administrateur qui prend votre session le peut.

## Barre d’état

Une ligne reste visible en bas de la fenêtre, dans toutes les vues.

| Zone | Contenu |
| --- | --- |
| Serveur | Serveur et compte WAPT. Un clic ouvre la connexion. « Session fermée » si elle a expiré. |
| Relevé | Âge du relevé, mis à jour tout seul. La date exacte est dans l’infobulle. |
| Cochés | Nombre de postes cochés, même hors du filtre. Un clic ouvre Postes. |
| Lectures | Nom, temps écoulé, avancement et **Arrêter**. Un clic sur le nom ouvre la vue. **+2** ouvre la liste complète quand la place manque. |
| Nouveau relevé prêt | Raison de l’attente et bouton **Afficher** |
| Messages | Cloche et nombre de messages non lus |

Une valeur inconnue s’affiche « – », jamais zéro. Dans une petite fenêtre, les étiquettes s’effacent avant les valeurs. Un nom coupé se lit en entier dans son infobulle.

## Cloche des messages

La cloche garde les messages de la session, du plus récent au plus ancien, avec l’heure, le genre et la lecture concernée. Un message répété tient sur une ligne avec le nombre de fois.

- Deux accès au même historique : la cloche, ou un clic sur le message du pied de page. Quand la barre d’état est coupée, l’icône d’horloge du pied de page remplace la cloche. Échap ferme et rend le clavier à l’endroit de départ.
- Le bouton d’un message reste tant que son action a un sens. Il disparaît après un nouveau relevé ou une déconnexion si le résultat n’existe plus.
- **Tout effacer** vide l’historique. Se déconnecter aussi. Une session expirée garde les messages, sans leurs boutons, pour comprendre ce qui s’est passé.
- 200 messages au plus. Ils restent en mémoire et disparaissent à la fermeture. Rien n’est écrit sur le disque.
- Les messages d’attente, comme « Lecture des postes… », n’y entrent pas. Seul le résultat compte.
- Aucun message de WAPTEXT ne contient de mot de passe. Par sécurité, un texte venu d’un serveur est aussi filtré : ce qui suit « mot de passe : », « token= » ou « Bearer » est remplacé par des points.
- Un message très long tient sur trois lignes dans le pied de page. Il est entier dans la cloche.

## Confirmer, comprendre un échec

### Avant de confirmer

- **Deux listes courtes.** « Ce qui va se passer » et « Ce qui ne se fera pas ». Elles sont écrites par le moteur pour chaque écriture : renommage, déplacement, redémarrage, services, comptes, groupes, unités, mots de passe, déploiement, étape de campagne, droits WAPT et WADS.
- **Seuls les effets garantis sont annoncés.** Ce qui dépend du domaine ou du poste s’écrit avec « peut ».
- **Avant et après, côte à côte.** Pour l’annuaire, un renommage ou un déplacement, un tableau donne chaque valeur lue avant et celle qui sera écrite. « Aucune valeur visible » veut dire vide ou masquée à votre compte. Si une valeur n’a pas pu être lue, la confirmation est refusée : relisez la fiche.
- **Le compte utilisé.** La fenêtre nomme le compte d’annuaire qui fera l’écriture. En changer annule la demande.
- **Un compte à rebours.** « Expire dans 1 min 59 s ». À zéro, la fenêtre se ferme, rien ne part et la barre du bas dit « Confirmation expirée. Relancez la demande. »
- **Annuler garde le focus.** Un accord cliqué trop tard ne part pas, même si l’affichage a pris du retard ou si le PC sort de veille.
- **Une confirmation locale n’expire pas.** Supprimer un profil de compte, par exemple, garde son rappel et n’affiche aucun délai.

### Quand une action échoue

Une seule forme : ce qui n’est pas fait, ce qui est établi, la cause.

| La barre du bas dit | Ce que cela veut dire |
| --- | --- |
| « Redémarrage non effectué, rien n’a été envoyé. » | Aucune demande n’est partie. |
| « Redémarrage refusé, rien n’a été modifié. » | Le service a répondu non. |
| « Redémarrage du service fait en partie. » | Une première étape est faite, pas la suite. |
| « Redémarrage à vérifier. » | La demande est partie, le résultat n’est pas connu. Contrôlez avant de recommencer. |
| « Lecture du service non terminée. » | Une lecture n’a pas abouti. |

- **« Rien n’a été envoyé » ne s’affiche que si le moteur le sait.** Un résultat incertain n’est jamais présenté comme une absence d’envoi.
- **Un bouton propose la suite quand elle existe** : Ouvrir la connexion, Ouvrir les réglages, Ouvrir Comptes, Actualiser le parc, Relancer la vérification, Relire la fiche. Il ne relance jamais l’écriture.
- **Annuler une confirmation n’est pas une erreur.** Le message garde un ton neutre.

### Pendant une opération

La barre dit « Lecture · 3 s », « Contrôle · 2 s » ou « Écriture · 4 s ». Avant votre accord, une écriture n’est encore qu’un contrôle. Pendant la question, elle dit « En attente de votre accord ».

### Un bouton est grisé

- Passez la souris dessus : l’infobulle et la barre du bas disent ce qui lui manque. Par exemple « Cochez d’abord des postes dans la liste. »
- Au clavier, Tab s’arrête dessus et lit la même explication. Entrée et Espace n’y font rien.
- Dans une fenêtre de confirmation, l’explication s’affiche près du bouton.

### Un écran est vide

| Situation | Ce que dit l’écran | Boutons |
| --- | --- | --- |
| Rien n’est chargé | Aucun relevé chargé pour l’instant | Charger le parc, Essayer la démonstration |
| Les filtres cachent tout | Aucun poste ne correspond aux filtres, avec le nombre de postes masqués | Effacer les filtres |
| Le serveur a répondu sans aucun poste | Relevé chargé, aucun poste visible | Vérifier le compte, Actualiser |
| Un groupe s’est fermé après une actualisation | Groupe fermé après l’actualisation | Rouvrir le groupe, Revenir au parc complet |

- **Rouvrir le groupe** retrouve les mêmes postes par leur UUID, avec leurs valeurs actuelles, et dit combien sont retrouvés. Une fiche sans UUID sûr n’est pas reprise. Aucune case n’est recochée.
- **Un parc à zéro poste reste distinct d’un parc jamais chargé.** WAPTEXT propose de vérifier le compte. Il ne conclut pas à un manque de droits.
- Dans Lots et vagues, les compteurs affichent « – » tant qu’aucun relevé n’est chargé.

## Lecture seule

Le cadenas **Lecture seule** se trouve en haut de l’écran, sur toutes les vues. Un clic l’active. Vous pouvez alors tout consulter, sans risque d’envoyer une modification.

- Un bandeau rappelle l’état tant qu’il dure. Il porte le bouton **Désactiver**.
- Les commandes d’écriture sont grisées. Leur infobulle donne la raison.
- Une confirmation ouverte est annulée. Un aperçu déjà préparé est à refaire.
- Pour revenir en arrière : un clic sur **Désactiver** ou sur le cadenas, puis une confirmation simple. Aucun mot de passe n’est demandé.
- Le choix est gardé. Une fenêtre fermée en lecture seule se rouvre en lecture seule.

Chaque activation, désactivation et refus laisse une ligne `readonly` dans le journal de diagnostic, sans nom ni cible.

Le refus vient du programme, pas seulement de la page. Il vaut aussi pour la console de commandes, le panier, les campagnes et les séries. Le message est toujours le même : « Lecture seule activée. Rien n’a été envoyé. »

### Ce qui est refusé, ce qui reste possible

La règle : rien ne part vers le parc, l’annuaire, un poste ou le serveur, et la configuration partagée ne change pas.

| Refusé | Toujours possible |
| --- | --- |
| Déployer, auditer, redémarrer, relancer un service, préparer une étape de campagne | Lire le parc, les fiches, l’inventaire, les rapports et le suivi |
| Modifier, créer, déplacer ou retirer un objet de l’annuaire, et préparer ces gestes | Chercher, comparer, relire un champ, lire les droits, étudier un retrait |
| Renommer ou déplacer un poste | Préparer un plan de noms et l’exporter |
| Changer les droits WAPT, planifier ou annuler une réinstallation WADS, enregistrer son fichier CSV | Lire les droits et les réinstallations prévues, vérifier la sélection |
| Créer, signer ou envoyer un paquet, y compris celui des horaires | Contrôler un paquet et un certificat |
| Modifier le menu WAPT, les comptes enregistrés, le serveur et son certificat | Se connecter, se déconnecter, changer de compte pour lire |
| Enregistrer les règles de l’organisation, les lieux et les rattachements dans WAPTEXT-Master.json | Voir les aperçus, exporter un fichier |
| Ouvrir le partage d’un poste, son cache ou son dossier de journaux dans l’Explorateur, ouvrir le Bureau à distance | Lire l’état du cache et les journaux dans WAPTEXT |
| Annoncer ou annuler un redémarrage, écrire à une session ou la fermer, agir sur un service, demander un traitement des stratégies, vider le cache | Lire les services, les sessions, la protection, les stratégies et l’historique d’un poste |
| Réveiller un poste, demander une recherche Windows Update, retirer une fiche | Lire les adresses de réveil et les correctifs connus |

Trois cas à connaître :

- **L’affichage reste réglable.** Thème, colonnes, filtres, tableaux, widgets et cases de fonctionnalités s’enregistrent, y compris dans le fichier portable. Ils ne touchent ni le parc, ni l’annuaire.
- **Le cahier local de l’annuaire reste utilisable.** Notes, relevés, index et sauvegardes restent sur ce PC.
- **LAPS se consulte et se copie encore.** C’est une lecture. Masquer l’écran oublie l’accès lu.

L’Explorateur est refusé parce qu’il donnerait un accès en écriture au poste, hors de WAPTEXT.

### Distribuer une copie en lecture seule

Activez la lecture seule dans la copie portable, puis distribuez le dossier. Chaque fenêtre s’ouvre alors protégée. N’importe qui peut la désactiver d’un clic : c’est une protection contre les erreurs, pas un droit d’accès.

Un profil d’affichage exporté ne contient jamais cet état. L’importer ne l’active pas et ne le lève pas.

## Masquer l’écran

Le bouton **Masquer** se trouve en bas à droite. Le raccourci est **Ctrl Maj M**. L’écran se couvre aussitôt et plus rien n’est lisible.

- Les fenêtres et les menus se ferment. La confirmation en attente est annulée, sans effet.
- L’accès LAPS est oublié. Un mot de passe LAPS copié depuis WAPTEXT quitte le presse-papiers s’il y est encore.
- Les valeurs relues dans l’annuaire et les mots de passe saisis sont effacés.
- Un clic ou une touche reprend le travail. La sélection, les filtres et les lectures déjà faites sont là. Ce geste n’agit pas sur l’écran retrouvé.
- Les aperçus de modification sont à refaire. Un message le dit quand une demande a été annulée.
- **Un envoi déjà parti continue.** Le rideau l’indique, puis dit quand il est terminé. Le résultat vous attend au retour. Une lecture longue ou une vague continue aussi.

**Ce n’est pas un verrou.** Toute personne devant le PC peut reprendre. En quittant votre poste, verrouillez la session avec Windows + L.

### Masquage après inactivité

**Configuration → Réglages et transferts → Masquage après inactivité** propose Désactivé, 5, 10, 15 ou 30 minutes. Il est désactivé au départ.

- Un clic, une touche, la molette ou un mouvement de souris relance le délai.
- Au retour de veille, le premier geste couvre l’écran si le délai est dépassé. Il n’actionne rien.
- Une projection en plein écran suspend le délai. Le bouton et le raccourci restent utilisables.

### Ce qui reste derrière le rideau

Trois fenêtres ne se ferment pas, pour ne rien perdre. Elles sont cachées et reviennent à la reprise.

- une présentation en cours de composition ;
- le suivi des paquets d’un poste, qui continue de lire ;
- une fenêtre qui attend la réponse du serveur, sans le mot de passe saisi.

## Icône de la barre des tâches

- L’icône montre l’avancement d’un envoi, ou une animation pendant une lecture de plus de deux secondes.
- Quand la fenêtre est réduite ou derrière une autre, l’icône clignote une fois à la fin d’une lecture longue ou d’un envoi, en cas d’échec, et quand un indicateur de Supervision atteint son seuil. Plusieurs fins à moins d’une seconde d’écart donnent un seul clignotement.
- Un échec laisse l’icône rouge jusqu’au retour dans WAPTEXT.
- La fenêtre ne passe jamais devant votre travail. Aucun nom de poste ne sort de la fenêtre. Le détail attend dans la barre d’état.

Une actualisation automatique réussie ne clignote pas. Ratée, elle se signale, car les chiffres affichés ne suivent plus le parc. Une lecture que vous arrêtez ne clignote pas.

### Seuils

Le premier relevé d’une session sert de référence : un seuil déjà atteint ne clignote pas. Ensuite, seul un passage au-dessus du seuil compte. Le calcul porte sur le parc entier et sur tous vos tableaux, même si un filtre est actif à l’écran. Une mesure absente ne compte ni comme zéro ni comme un retour sous le seuil.

### Réglages

**Réglages → Fonctionnalités → Interface** : Avancement sur l’icône Windows, Icône qui clignote après une lecture longue, après un envoi, quand un seuil est atteint. Chaque case agit seule.

### Ce que Windows décide

- Windows décide de l’aspect exact. Une icône masquée dans la zone de débordement ou une session distante sans barre des tâches ne montrent rien. La console continue normalement.
- L’animation des lectures en tâche de fond dépend des voies de lecture du même lot. La première connexion est suivie dans tous les cas.

## Clic droit partout

Un clic droit sur un compte, un groupe, une unité, un site ou un paquet propose ce que WAPTEXT sait déjà faire avec cet objet. Le nom de la cible est écrit en haut, avec son type et son emplacement.

**Le menu ne modifie rien.** Il lit, ouvre un écran, prépare un aperçu ou encadre le bouton à utiliser. Un seul élément est encadré à la fois. L’envoi garde son bouton et sa confirmation.

### Au clavier

- **Menu**, ou **Maj + F10** : ouvrir le menu de la ligne.
- **Flèches**, **Début**, **Fin** : parcourir le menu. **Entrée** choisit. **Échap** ferme et revient à la ligne.
- Liste sans bouton : **Tabulation** entre dans la liste, puis les flèches, Début et Fin changent de ligne.

### Où cliquer et ce qui est proposé

| Objet | Où | Gestes |
| --- | --- | --- |
| Compte | Explorateur AD : résultats, membres d’un groupe, membres imbriqués, responsable, comptes observés, copies locales. Vue du poste : Utilisateurs | Lire la fiche et les groupes, rechercher dans l’annuaire, ouvrir la copie locale, voir ses postes, groupes imbriqués, dernière connexion, verrouillages, puis déverrouiller, mot de passe, expiration du mot de passe, échéance, groupe, correction, déplacement, activation, désactivation, options de sécurité, examen avant retrait |
| Groupe | Explorateur AD : résultats, groupes d’un compte, groupes imbriqués, copies locales. Vue du poste : Annuaire | Lire la fiche et les membres, rechercher, membres imbriqués, ajouter un membre, corriger, déplacer, supprimer un groupe vide |
| Lien entre un compte et un groupe | Explorateur AD : groupes d’un compte, membres d’un groupe | Retirer le compte de ce groupe, ou retirer ce membre du groupe |
| Unité | Explorateur AD : arborescence, favoris, recensement. Serveur WAPT : Unités d’organisation. Répartitions du tableau de bord, de Supervision et de l’analyse du parc | Afficher le contenu, charger les sous-unités, voir les postes, favori, créer une sous-unité ou un groupe, examiner avant retrait |
| Site | Sites et carte : tableau et repères. Configuration → Sites et codes → Sites et lieux. Serveur WAPT : Sites AD. Les mêmes répartitions | Voir dans Postes, examiner les signaux, préparer un lot, voir dans Sites et carte, imprimer la fiche, modifier, dupliquer ou supprimer le lieu |
| Paquet | Dépôt, Analyse du parc → Requêtes serveur | Installations, suivre cette version, préparer une installation |
| Paquet d’un poste | Vue du poste : Paquets. Analyse du parc → Requêtes serveur, quand la ligne cite un poste du relevé | File et journal du paquet, débloquer ce paquet |

Chaque objet se copie aussi : nom, identifiant, chemin ou version.

Seuls les gestes possibles pour la ligne apparaissent. Un groupe vu dans la fiche d’un compte propose moins de gestes qu’un groupe trouvé par une recherche : sa propre fiche n’est pas encore lue. Un groupe seulement cité, dans une comparaison par exemple, propose de copier son chemin. Une ligne sans geste affiche « Aucune action ».

### Quand un geste ne peut pas aller au bout

- **Geste grisé** : son infobulle donne la raison, par exemple « Aucun poste du relevé n’indique cette unité. »
- **Lieu sans code WAPT** : ses postes ne sont pas connus. Le menu écrit « sans code WAPT » au lieu d’un nombre et grise les gestes qui en dépendent.
- **Geste absent de la fiche** : le message donne la règle lue pour ce compte ou ce groupe, et la ligne correspondante s’affiche.
- **La liste a changé** pendant que le menu était ouvert : rien ne part, un message demande de choisir de nouveau la ligne.
- **Une lecture refusée ou un changement d’écran** arrête la suite. Rien ne reprend plus tard.
- **Lecture seule** : consulter reste possible. Les gestes qui mènent à un envoi sont grisés.

## Trier, filtrer et copier une liste

Les listes de la console se manient comme celle de **Postes**. Chaque écran garde ses données et ses boutons.

### Trier et filtrer

- Cliquez sur un titre pour trier, encore une fois pour inverser. Une donnée absente, « – », reste en fin de liste dans les deux sens.
- L’entonnoir à côté du titre ouvre le filtre de la colonne : une partie du texte, une ou plusieurs valeurs cochées, ou **Non renseigné**. Rien ne change avant **Appliquer**.
- Plusieurs filtres se cumulent. **Effacer les filtres** les retire tous. Le nombre de lignes affichées reste écrit au-dessus de la liste.

### Choisir ses colonnes

**Colonnes** affiche, masque et ordonne les colonnes. Glissez le bord d’un titre pour changer sa largeur. Sur un petit écran, la première colonne n’est plus figée si elle cache les autres.

Les colonnes de l’annuaire, des lieux, du journal et du bilan Windows sont retenues pour la prochaine ouverture. Celles des listes de passage tiennent le temps de la séance.

### Une liste au clavier

| Touche | Effet |
| --- | --- |
| ↑ ↓, Page préc., Page suiv., Début, Fin | Passer d’une ligne à l’autre |
| Entrée | Ouvrir la ligne, déplier son détail, ou lancer sa première commande |
| Espace | Cocher la ligne, quand la liste a des cases |
| Ctrl + C | Copier la ligne courante, ou les lignes cochées |
| Maj + F10 | Ouvrir le menu du clic droit |
| Alt + ← →, sur un titre | Déplacer la colonne |

### Copier et enregistrer

**Copier** et **Enregistrer en CSV…** prennent les lignes cochées s’il y en a, sinon toutes les lignes affichées, avec les colonnes et le tri de l’écran. Une colonne de boutons ne part jamais. Une liste de 120 lignes au plus montre ses phrases entières. Au-delà, le texte coupé se lit au survol. L’enregistrement se coupe avec le réglage « Export CSV des tableaux ».

### Les écrans concernés

- Analyse du parc → Requêtes serveur : rapports et résultats.
- Fiche d’un poste : paquets, logiciels, correctifs Windows.
- Annuaire : résultats et contenu d’une unité, membres et groupes, objets déjà lus, copie hors connexion, autorisations, attributs techniques.
- Dépôt, WADS, lots et revue des droits.
- Sites et lieux, sites de la carte.
- Déploiement → Suivi : reçus de la session et journal.
- Tableau de bord : bilan Windows et données d’un widget. Supervision : détail d’un widget.
- Console : une réponse d’au moins dix lignes. Si une de ses données n’a pas de colonne, elle garde son texte.

Une liste de l’annuaire ou du suivi de moins de dix lignes reste un tableau simple.

### Annuaire

- Tous les résultats sont dans une seule liste. Il n’y a plus de pages à tourner.
- La case d’en-tête coche ce que la liste montre, filtres de colonnes compris. La limite reste de 100 objets : au-delà, la demande est refusée et la sélection ne change pas.
- Après une relecture, la liste garde son tri, ses filtres, sa ligne et sa hauteur. Une autre recherche repart sans filtre. La fiche d’un autre compte ou d’un autre groupe aussi.
- Un filtre de colonne ne change que la liste affichée. Les boutons de la recherche, comme **Enregistrer la liste** ou **Afficher dans Postes**, portent sur tous les objets retenus. Une phrase le rappelle dès qu’un filtre est posé.

## Imprimer

**Imprimer** ouvre d’abord la feuille telle qu’elle sortira. Rien ne part à l’imprimante avant un second clic sur **Imprimer**. Rien n’est redemandé au serveur : la feuille reprend ce qui est déjà chargé.

| À imprimer | Où |
| --- | --- |
| Liste des postes | Postes → **Imprimer** : les postes cochés, sinon toute la liste filtrée, avec les colonnes et le tri affichés |
| Résultat d’une requête | Analyse du parc → Requêtes serveur → **Imprimer** : toutes les pages du filtre |
| Tableau de supervision | Supervision → **Imprimer**, ou **Imprimer** dans le détail agrandi d’un widget |
| Fiche de poste | Vue du poste → bouton **Imprimer** à côté du nom, ou clic droit sur un poste |
| Fiche de site | Sites et carte → Site actif → **Imprimer la fiche**, ou clic droit sur un site ou un lieu |

**Ctrl + P** ouvre le même aperçu depuis ces écrans. Une seconde fois, il imprime. Ailleurs, un message dit quels écrans s’impriment.

### Ce que porte la feuille

- Le titre, le **périmètre** (parc complet, postes cochés, recherche, filtres), la date du relevé et la date d’édition.
- Les totaux, puis les faits et les tableaux. Les en-têtes se répètent sur chaque page. Le bas de page donne le titre et le numéro.
- **Une donnée absente s’écrit « – », jamais 0.** Un état que WAPT n’a communiqué pour aucun poste de la liste donne un total « – ». Un relevé partiel le dit sur la feuille.
- **« sur 80 renseignés »** sous un total : WAPT n’a donné cet état que pour 80 postes de la liste. Le total ne dit rien des autres. Sur la fiche de site, « renseignements partiels » sous **À examiner** a le même sens : d’autres postes peuvent être concernés.

Au départ, dix colonnes sont cochées, la feuille tourne en paysage si le tableau est large et le nombre de pages s’affiche à côté du titre. **Colonnes** ajoute ou retire une colonne. La feuille nomme celles qui ne sont pas imprimées.

### Fiche de site

Une page pour préparer un passage : totaux par motif, commune et coordonnées du lieu, **postes à examiner** avec leur service, leurs motifs, leur dernier contact, leur modèle et leur système, puis la répartition par service, modèle et système.

Elle suit le filtre de la carte et l’écrit dans le périmètre. Elle ne contient ni itinéraire, ni position de poste, ni nom d’utilisateur, ni adresse IP.

### Confidentialité

- La **fiche de poste** porte l’utilisateur, l’adresse IP et l’UUID. Une donnée masquée dans Postes y reste « Masqué ».
- Fermer l’aperçu, masquer l’écran ou se déconnecter efface la feuille. Une fiche qui arrive pendant que l’écran est masqué ne s’affiche pas.
- Un nouveau relevé ne change pas une feuille ouverte : elle porte sa date.

### Limites de l’impression

- Un tableau s’imprime jusqu’à 5 000 lignes. Au-delà, un message demande de filtrer : la liste n’est jamais coupée sans le dire.
- Le nombre de pages est une estimation. L’imprimante, ses marges et ses polices ont le dernier mot.
- La fenêtre d’impression est celle de Windows. WAPTEXT ne sait pas si la feuille est sortie, d’où « Édité le » et non « Imprimé le ».
- Le titre et le numéro en bas de page demandent une version récente de WebView2. Sans elle, seul ce bas de page manque.
- « Coordonnées » veut dire commune, latitude et longitude. Le référentiel des lieux ne contient ni adresse postale, ni téléphone.
- L’Explorateur AD, les lots, le suivi et le dépôt n’ont pas encore leur bouton Imprimer.

## Confort, dates et raccourcis

### Confort de lecture

**Configuration → Réglages et transferts**, première carte. Le choix s’applique tout de suite, dans WAPTEXT seulement. Windows garde ses propres réglages.

| Réglage | Choix | Effet |
| --- | --- | --- |
| Densité | Confort, Compact, Très compact | Lignes et cartes plus serrées. Le texte garde sa taille. |
| Taille du texte | 100, 115, 130 % | Toute la page grandit, comme le zoom d’un navigateur. Le menu se replie dès que la place manque. |
| Contraste | Normal, Renforcé | Bordures et textes secondaires plus nets. Les couleurs d’état ne changent pas. |

- « Affichage d’origine » remet les trois réglages au départ. Le bouton n’apparaît que si l’un d’eux a changé.
- Les choix reviennent au lancement suivant, avant le premier affichage. Ils valent en clair et en sombre.
- Ctrl + molette change aussi la taille, pour la session. Cliquer sur la taille choisie la redonne.

### Les mêmes dates et les mêmes mots

- Une seule forme : `30/12/2026 18:24 · il y a 3 h`, à l’heure du PC. L’infobulle donne l’heure UTC. L’âge avance tout seul, sans relire le serveur.
- Un jour sans heure reste un jour. Une date absente s’affiche « – ». Une date illisible garde son texte d’origine.
- Un même état porte partout le même mot : OK, À mettre à jour, En cours, En attente, Avertissement, Erreur. Le code WAPT est dans l’infobulle.
- Un code que WAPTEXT ne connaît pas s’affiche « Inconnu », avec son code dans l’infobulle. Dans une phrase ou un graphique, il est écrit à côté : « Inconnu (CODE) ».
- Dans Analyse, une recherche sur l’état accepte le mot affiché ou le code WAPT : « en cours » ou « RUNNING ».
- La date d’un correctif Windows reste comme WAPT l’envoie : son jour et son mois peuvent être inversés.
- Les textes copiés, les fichiers exportés et les journaux gardent leur format habituel. L’âge n’y entre pas.

### La touche « ? »

« ? » ouvre la feuille des raccourcis : ceux de l’écran ouvert d’abord, puis ceux de toute l’application. « ? » ou Échap la referme.

- Dans un champ de saisie, « ? » s’écrit normalement. Le bouton « Raccourcis de cet écran », sous l’aide de l’écran (icône « i » du titre), ouvre alors la feuille.
- La feuille ne change aucune touche. Une fonction coupée retire sa ligne.

| Partout | Effet |
| --- | --- |
| Ctrl + K | Rechercher une personne, un poste ou un outil, ou [agir directement](RECHERCHE-ET-LIENS.md#ctrl--k) |
| Tab dans Ctrl + K | Voir les gestes du résultat. Échap revient aux résultats. |
| F12 | Ouvrir la Console, puis revenir |
| Ctrl + P | Aperçu avant impression |
| Alt + flèche gauche | Écran précédent |
| Ctrl + Maj + M | Masquer l’écran |
| Échap | Fermer la fenêtre ou le menu |
| Flèches, Début, Fin | Changer d’onglet en haut de l’écran (Renommage, Maintenance…) |
| Alt + ↑, Alt + ↓ | Poste voisin, dans la [vue du poste](FICHE-DU-POSTE.md) |

### Au clavier et avec un lecteur d’écran

- **Aller au contenu** : premier arrêt de la touche Tab. Entrée passe le bandeau et le menu.
- **Après une fenêtre**, le curseur revient sur le bouton qui l’a ouverte. Si la liste a été redessinée, il va sur le même bouton de la nouvelle liste. Si le bouton a disparu, il va sur le titre de l’écran.
- **Annonces** : la cible, la sélection de postes et la sélection de l’annuaire sont dites une fois par changement, une fois les lectures finies. Rien n’est dit pendant que vous tapez la cible.
- **Tableaux** : chacun a un nom, et chaque titre de colonne est relié à ses cases.

#### Sans la couleur

Chaque état garde un signe et un mot.

| Signe | Sens |
| --- | --- |
| ✓ | Bon |
| ! | À regarder |
| ✕ | Erreur |
| … | En cours ou en attente |
| ○ | Arrêté, annulé ou hors ligne |
| ? | Inconnu |

Sur la carte, chaque site a aussi son contour : octogone et ✕ pour une erreur, toit et ! pour un signal, rectangle arrondi et ✓ sans signal, rectangle droit et ○ sans poste. La légende est sous la carte. Au tableau de bord, un poste joignable a un disque plein, un poste hors ligne un anneau, un poste sans information un tiret.

### Régler ces fonctions

Configuration → Réglages et transferts → Fonctionnalités, groupe Interface :

- « Confort de lecture, densité, taille et contraste » : coupé, l’affichage d’origine revient et la carte disparaît. Les choix sont gardés pour plus tard.
- « Feuille des raccourcis (touche ?) » : coupée, « ? » n’ouvre plus rien et le bouton disparaît. Les raccourcis marchent toujours.
- « Annonces pour lecteur d’écran » : coupées, les compteurs restent à l’écran.

Les dates, les mots, les signes, « Aller au contenu » et le retour du curseur ne se coupent pas.

### Limites du confort et du clavier

- La taille du texte passe par le zoom de la fenêtre Windows. Elle n’a pas été essayée sur un vrai poste, ni sur un écran de faible résolution.
- Les annonces n’ont pas été écoutées avec le Narrateur ni avec NVDA.
- Sur la carte, un groupe de sites donne son nombre, sans état. Agrandir la carte pour voir chaque site.

## Couper une de ces fonctions

**Configuration → Réglages et transferts → Fonctionnalités**, section Interface.

| Case | Effet quand elle est décochée |
| --- | --- |
| Travailler pendant une lecture | Chaque demande fige la page jusqu’à sa réponse, comme avant. |
| Plusieurs lectures en même temps | Une seule lecture à la fois. La page reste utilisable. |
| Barre d’état | La barre disparaît. Le pied de page reprend **Arrêter** et **Nouveau relevé prêt**. |
| Cloche et historique des messages | La cloche disparaît et aucun message n’est gardé. |
| Garder l’écran après une coupure | L’écran se vide, comme avant. Un relevé conservé ouvert se ferme aussi si une connexion échoue. |
| Retrouver les postes cochés après une actualisation | Pas de bandeau. |
| Reprendre la dernière vue au lancement | Rien n’est retenu et la vue gardée est effacée. |
| Relevé du parc gardé sur ce PC | Rien n’est gardé ni proposé. L’effacement reste possible. |
| Lecture seule | Le cadenas disparaît. Si la protection est active, elle le reste et le cadenas reste visible pour en sortir. |
| Masquage de l’écran | Le bouton, le raccourci, le réglage et le délai disparaissent. |
| Aide des écrans | L’explication des boutons grisés disparaît avec les autres aides. |

Les deux listes d’une confirmation, son délai et la forme des erreurs ne se coupent pas. Ce sont des protections.

### Revenir à la 3.5-25

Rien à préparer. Elle garde sans les appliquer la densité, la taille du texte et le contraste. Vos vues de Postes attendent dans le profil Windows.

### Revenir à la 3.5-24

Une version 3.5-24 ou antérieure ne connaît ni ces deux réglages, ni la palette accessible. Elle refuse un fichier portable qui les contient, ou ignore l’affichage enregistré dans le profil Windows. **Avant de revenir en arrière, désactivez la lecture seule et le délai, puis reprenez la palette standard.** Ils disparaissent alors du fichier. Une copie du fichier gardée avant la mise à jour convient aussi.

À partir de la 3.5-25, un fichier portable enregistré par une version plus récente s’ouvre normalement. Ses options d’affichage inconnues y restent, sans effet.

## Limites

- Les écritures, la connexion, les déploiements, les droits, les réglages et les boîtes de fichiers figent la page comme avant. C’est voulu : une seule opération de ce genre à la fois.
- L’écran Annuaire attend le résultat de sa lecture. Deux recherches en même temps n’y sont pas possibles.
- Afficher un nouveau relevé décoche les postes et ferme les groupes. Le bandeau propose de recocher ce qui est sûr.
- Avec une durée d’un jour, la comparaison d’un jour à l’autre n’a rien à montrer après un week-end.
- La position reprise est un rang de ligne. Si le parc a changé, la ligne peut être une autre. Fermer la fenêtre au clavier peut perdre les deux dernières secondes de la vue.
- Sur un relevé conservé, les durées comme « il y a 3 jours » et le filtre des contacts anciens se comptent jusqu’à maintenant, pas jusqu’à la date du relevé. Ce relevé n’entre pas dans « Évolution de la session ».
- L’offre d’ouvrir un relevé conservé demande une tentative de connexion : la console n’essaie rien seule.
- Les délais d’attente d’un vrai serveur WAPT et le chiffrement Windows des données gardées restent à vérifier sur un poste de recette.
- Le résultat d’une lecture d’annuaire arrivé pendant que vous étiez ailleurs reste jusqu’à votre retour. Il disparaît avec un changement de compte ou de relevé.
- L’âge du relevé dépend de l’horloge du PC.
- La cloche n’est pas un journal. Elle ne prouve pas ce qui a été fait.
- Une lecture de l’annuaire ou un contrôle de poste s’arrête à sa prochaine étape, pas toujours dans l’instant.
- Six lectures WAPT au plus restent ouvertes côté serveur, arrêts compris. Au-delà, la suivante attend.
- La sauvegarde automatique des données locales de l’annuaire attend la fin d’une lecture d’annuaire. Elle est repoussée, pas perdue.
- Une demande qui attendait encore son tour à la fermeture n’est pas envoyée.
- Pendant une confirmation affichée, une recherche d’annuaire ou un contrôle de poste est refusé avec le motif. Une lecture WAPT peut partir.
- Afficher un nouveau relevé annule un envoi WAPT préparé et pas encore confirmé. Il faut le préparer de nouveau.
- Si une lecture s’interrompt sur une erreur interne, la console reste ouverte. L’écran Annuaire repart alors de zéro et ce qui y était préparé est à refaire. Une erreur interne pendant une écriture ferme WAPTEXT, comme avant, parce que son issue ne se devine pas.
- Les listes disent ce que WAPTEXT demande. Elles ne prédisent pas la réaction du domaine, d’une stratégie de groupe ou d’un autre outil.
- La console de commandes garde ses propres messages. La barre du bas y affiche « Opération » sans préciser lecture ou écriture.
- « Rouvrir le groupe » dure le temps de la session. Une déconnexion l’oublie. Dans le tableau de bord, un groupe de widgets fermé ne se rouvre pas : refaites-le depuis les widgets.
- Le minuteur de la page s’arrête une seconde au plus avant celui du moteur. C’est voulu.
- Un seul bouton est proposé par erreur, et seulement pour les causes reconnues.
- La lecture seule vaut pour cette fenêtre. Une autre fenêtre déjà ouverte ne change pas avant son redémarrage.
- Si l’enregistrement du choix est refusé, la lecture seule s’applique quand même jusqu’à la fermeture. Le bandeau le précise.
- Pendant une opération, l’en-tête attend et le cadenas aussi. **Masquer** reste utilisable.
- Une fenêtre Windows ouverte par WAPTEXT reste visible devant le rideau : choix d’un fichier, saisie d’un mot de passe.
- L’actualisation automatique du parc attend la reprise, pour garder la sélection.
