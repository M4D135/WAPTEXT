# Travailler dans la console

Cette page décrit ce qui est commun à toutes les vues : les lectures en tâche de fond, la barre du bas, les confirmations, la lecture seule et le masquage de l’écran. La connexion au serveur est décrite dans [Configuration](CONFIGURATION.md#connexion-en-trois-étapes), les reçus d’envoi dans [Campagnes](CAMPAGNES.md#un-reçu-pour-chaque-envoi-direct) et le journal dans [Suivi et requêtes](SUIVI-REQUETES.md#journal-des-interventions).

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

Se déconnecter ou changer de compte arrête les lectures. Leur résultat est jeté, même s’il arrive plus tard. Une session expirée (réponse 401) ou un profil modifié ferme la session. Un délai dépassé ou un refus ne la ferme pas.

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
| Ouvrir le partage d’un poste, son cache ou son dossier de journaux dans l’Explorateur | Lire l’état du cache et les journaux dans WAPTEXT |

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

## Couper une de ces fonctions

**Configuration → Réglages et transferts → Fonctionnalités**, section Interface.

| Case | Effet quand elle est décochée |
| --- | --- |
| Travailler pendant une lecture | Chaque demande fige la page jusqu’à sa réponse, comme avant. |
| Plusieurs lectures en même temps | Une seule lecture à la fois. La page reste utilisable. |
| Barre d’état | La barre disparaît. Le pied de page reprend **Arrêter** et **Nouveau relevé prêt**. |
| Cloche et historique des messages | La cloche disparaît et aucun message n’est gardé. |
| Lecture seule | Le cadenas disparaît. Si la protection est active, elle le reste et le cadenas reste visible pour en sortir. |
| Masquage de l’écran | Le bouton, le raccourci, le réglage et le délai disparaissent. |
| Aide des écrans | L’explication des boutons grisés disparaît avec les autres aides. |

Les deux listes d’une confirmation, son délai et la forme des erreurs ne se coupent pas. Ce sont des protections.

### Revenir à la 3.5-24

Une version 3.5-24 ou antérieure ne connaît pas ces deux réglages. Elle refuse un fichier portable qui les contient, ou ignore l’affichage enregistré dans le profil Windows. **Avant de revenir en arrière, désactivez la lecture seule et le délai.** Ils disparaissent alors du fichier.

## Limites

- Les écritures, la connexion, les déploiements, les droits, les réglages et les boîtes de fichiers figent la page comme avant. C’est voulu : une seule opération de ce genre à la fois.
- L’écran Annuaire attend le résultat de sa lecture. Deux recherches en même temps n’y sont pas possibles.
- Afficher un nouveau relevé décoche les postes et ferme les groupes, comme avant.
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
