# Sites et configuration portable

[**Télécharger la version portable pour Windows x64**](https://github.com/M4D135/WAPTEXT/releases/download/v3.5-30/WAPTEXT-3.5-30-Portable-x64.zip)

La version 3.5-30 tient dans **une seule archive**. Extrayez tout le ZIP dans un dossier Windows local accessible en écriture. Conservez les ressources Web, les chargeurs WebView2 et les licences à leur emplacement. Le moteur WebView2 Evergreen x64 doit être disponible. La préparation hors ligne fonctionne sans serveur WAPT ni droit administrateur. Pour compléter les codes depuis Active Directory, utilisez un poste Windows du domaine concerné avec accès en lecture aux unités de sites.

| Besoin | Programme du dossier extrait |
| --- | --- |
| Modifier le dossier portable et travailler sur le parc | `WAPTEXT.exe` à la racine. Le marqueur `WAPTEXT.portable` active la sauvegarde automatique. |
| Préparer un nouveau fichier à partir de plusieurs sources | [WAPTEXT Config 1.1.12](../Atelier/README.md) dans `Config/WAPTEXT-Config.exe`. Exemples fictifs dans `Config/Exemples`. |
| Contrôler le fichier actif ou utiliser le banc hors ligne | `waptext-cli.exe` à la racine. Les mesures sont dans `Banc` et les recettes dans `Banc/Recettes`. |


### Le panneau se referme ou le fichier est refusé

Vérifiez où se trouve l’exécutable **effectivement lancé**, y compris la cible d’un raccourci. Un lecteur réseau mappé garde une lettre de lecteur mais reste un partage. Fermez la console, copiez le dossier entier sur un disque local inscriptible et ouvrez sa copie de `WAPTEXT.exe`. Conservez votre fichier privé à côté. Une jonction ou un lien vers le partage reste refusé.

Quand l’enregistrement échoue, **Graphiques**, **Priorités** et **Évolutions** conservent le choix courant dans la fenêtre. **Session seule · Réessayer** écrit le panneau et les graphiques actuels si le support est redevenu accessible. Un refus au lancement exige de rouvrir l’application depuis un emplacement valide. Le profil Windows ne reçoit pas de copie de secours automatique.

Si `WAPTEXT-Master.json` est refusé, un encadré reste affiché en haut de la console et en donne la cause. **Ses restrictions ne s’appliquent pas non plus.** Une fonction masquée par ce fichier redevient donc disponible jusqu’à sa correction. Suivez le conseil affiché, puis relancez la console. Un fichier au contenu invalide est à corriger, à remplacer ou à retirer. Un fichier verrouillé, illisible ou créé par une version plus récente peut être valide et doit être conservé. Levez la cause, par exemple en utilisant cette même version sur le poste.

## Connexion en trois étapes

Le bouton **Connexion WAPT** ouvre trois étapes numérotées.

1. **Serveur trouvé** : l’adresse utilisée, le type de certificat et l’origine du réglage.
2. **Mode de connexion** : session Windows ou mot de passe.
3. **Connexion** : le compte, puis **Se connecter**.

Chaque étape indique « Fait », « En cours », « À vérifier » ou « À faire ». Un clic sur son titre y revient. Quand tout est déjà réglé, rien ne change : ouvrir la fenêtre, puis Entrée.

### Les réglages trouvés sur ce PC

**Autres réglages trouvés** affiche une carte par serveur connu. Elle donne la source, l’adresse, le certificat, l’origine et le dernier test.

| Source | D’où vient le réglage |
| --- | --- |
| Profil WAPTEXT | Enregistré par WAPTEXT dans le profil Windows ouvert |
| Console WAPT | Réglage de la console WAPT dans ce même profil Windows |
| Agent WAPT | Client WAPT installé. Son dossier est affiché, même s’il est personnalisé |
| Configuration portable | WAPTEXT-Master.json placé à côté du programme |
| Configuration du poste | WAPTEXT-Master.json déposé sur le PC pour tous les comptes |
| Adresse saisie | Adresse tapée dans **Serveur et certificat**, une fois testée |

- Deux réglages identiques forment une seule carte, qui cite les deux origines.
- Si la console et le client indiquent deux serveurs, WAPTEXT le dit et précise lequel il retient au premier lancement.
- Si aucun client WAPT n’est trouvé, la fenêtre le signale et propose d’ouvrir la page **Client WAPT**.
- **Utiliser ce serveur** remplace l’adresse enregistrée par WAPTEXT. La connexion attend ensuite un clic.

### Tester la lecture

Ce bouton envoie un seul appel à la page publique du serveur (`/api/v3/ping`). Il n’ouvre pas de session, n’envoie ni compte, ni mot de passe, ni cookie, et n’enregistre rien.

Le résultat donne le nom du serveur, sa version si elle est fournie, le certificat accepté ou refusé, le code HTTP et la durée. Une version absente s’affiche « – ». Un test réussi ne veut pas dire que le compte sera accepté. Si le serveur réserve cette page aux comptes connectés (HTTP 401 ou 403), WAPTEXT le dit : votre compte n’est pas en cause, il n’a pas été envoyé. Le texte commence toujours par « Test de lecture » et l’en-tête reste « WAPT non connecté ».

### Un refus, un geste

| Refus | Ce que WAPTEXT propose |
| --- | --- |
| Code temporaire demandé | Saisir le code temporaire |
| Mot de passe refusé | Ressaisir le mot de passe, avec un rappel sur le verrouillage du compte |
| Session Windows refusée | Utiliser un mot de passe, ou tester la lecture |
| Compte non autorisé | Utiliser un autre compte |
| Certificat d’un autre serveur | Corriger l’adresse |
| Autorité inconnue ou fichier CA illisible | Choisir le fichier CA, ou voir les réglages trouvés |
| Certificat hors dates | Vérifier l’heure de Windows, puis tester la lecture |
| Serveur introuvable ou injoignable | Corriger l’adresse, ou tester la lecture |
| Adresse qui ne mène pas à WAPT | Corriger l’adresse, ou voir les réglages trouvés |
| Serveur WAPT indisponible | Tester la lecture, ou voir le diagnostic |
| Profil WAPTEXT à vérifier | Corriger l’adresse, ou voir les réglages trouvés |
| Aucun serveur enregistré | Indiquer l’adresse, ou voir les réglages trouvés |
| Trop de demandes | Compte à rebours si le serveur donne un délai |
| Réponse incomplète ou session non confirmée | Voir le diagnostic |

Aucune connexion n’est relancée toute seule, même à la fin du compte à rebours. Pendant l’attente, **Se connecter** est désactivé pour ce serveur. La fermeture de la fenêtre ne l’efface pas. Aucun bouton ne contourne la vérification HTTPS.

### En-tête

- « WAPT connecté », avec « Certificat de session présent » ou « Certificat de session absent ».
- « WAPT non connecté · lecture locale uniquement ». Sur un écran étroit, seule la première partie reste visible.

Deux cases de la section Configuration retirent les boutons de test (**Test de lecture d’un serveur sans session**) et les cartes de serveurs (**Serveurs trouvés sur ce PC**). Rust applique aussi ces choix.

### Limites de la recherche et du test

- Aucune stratégie de groupe n’est lue. Le réglage commun à un PC passe par WAPTEXT-Master.json.
- WAPTEXT lit la configuration de la console WAPT du profil Windows ouvert. Il ne lit pas celle des autres comptes du PC.
- Un fichier CA doit appartenir à un réglage trouvé ou être choisi avec **Choisir le fichier CA…** pour servir au test.
- Le dernier test reste en mémoire dans la fenêtre. Il disparaît quand WAPTEXT se ferme.
- Un délai n’est retenu que s’il est compris entre 1 seconde et 1 heure. Sinon, WAPTEXT indique que le serveur n’en donne pas.
- Le test ne vérifie ni Kerberos, ni les droits du compte, ni le certificat de session.

## Connexion Windows avec WAPT 2.7

Dans **Connexion WAPT**, vérifiez le nom DNS complet et le certificat HTTPS, choisissez **Session Windows** et cliquez sur **Se connecter**. WAPTEXT utilise le compte Windows courant via SSPI. Il ne consulte aucun mot de passe mémorisé dans ce mode.

Depuis [WAPT 2.7](https://www.wapt.fr/fr/doc-2.7/wapt-changelog.html), le serveur peut traiter Kerberos directement. Le paquet officiel 2.7.0.19718 renvoie alors une session valide sans en-tête final `WWW-Authenticate`. WAPTEXT distingue les deux parcours.

- Si le serveur fournit un jeton Negotiate, SSPI doit le valider. Un jeton illisible, refusé ou en double interrompt la connexion. L’absence de preuve après un échange en plusieurs étapes interrompt également la connexion.
- Pour une première réponse HTTP 200 sans cet en-tête, seule une session Kerberos WAPT Enterprise 2.7.0 reconnue est admissible. L’identité du serveur repose ici sur le certificat HTTPS. WAPTEXT exige un cookie valide et la concordance du compte Windows, puis vérifie la version et l’identifiant du serveur avec `/api/v3/ping?with_version=1`. Il contrôle le compte, la méthode et la date d’authentification avec `/api/v3/user_infos`. Ces deux lectures utilisent la même origine HTTPS. Un ping anonyme ne suffit pas.
- Sur les anciens serveurs, le contrôle d’authentification mutuelle SPNEGO reste obligatoire. La vérification TLS reste active pour tous les modes. Les redirections sont refusées.

### Certificat temporaire et erreur HTTP 401

Le serveur peut traiter le nom court de la session Windows et renvoyer un compte qualifié par le domaine. Pour signer la demande de certificat, WAPT compare son nom commun au compte authentifié. En cas de différence, le serveur peut ouvrir la session sans fournir le certificat nécessaire à certaines lectures.

Si WAPT confirme le serveur et la session, mais refuse la lecture du compte avec un HTTP 401 ou 403 sans certificat client, WAPTEXT utilise une seule fois `/api/v3/get_temp_client_cert`. La demande de signature reprend exactement le compte confirmé par WAPT. La clé privée reste en mémoire. WAPTEXT établit une nouvelle connexion TLS avec le certificat reçu, puis vérifie à nouveau le serveur et le compte. Un second refus interrompt la connexion. Il n’y a ni nouvelle saisie, ni changement du compte, ni reprise automatique d’une opération sur le parc.

Dans **Diagnostic et journaux**, suivez ces étapes.

| Étape | Contrôle |
| --- | --- |
| `session_server` | Identifiant du serveur et version accessibles avec une session authentifiée |
| `session_account` | Compte, méthode Kerberos et date de la session |
| `session_cert` | Demande du certificat temporaire, uniquement si nécessaire |
| `kerberos / native_wapt` | Session entièrement confirmée |
| `client_cert / configured` | Certificat chargé pour les prochaines lectures |

Un premier 401 sur `session_account` peut donc être suivi d’une connexion réussie. En cas d’échec persistant, relevez uniquement les étapes, statuts et codes HTTP. Gardez les en-têtes, identifiants, cookies, journaux et certificats dans votre environnement privé.

La connexion à la console ne déverrouille pas les écritures directes des ACL ou des attentes WADS. Le contrôle de version correspondant reste limité aux serveurs déjà validés. Pour la configuration du serveur, consultez les [méthodes d’authentification WAPT](https://www.wapt.fr/fr/doc-2.7/wapt-security-configuration-console.html).

## Contrôler le serveur WAPT

Dans **Serveur WAPT → Serveur**, commencez par **Ce que je peux faire maintenant**. Les cinq lignes concernent la consultation du parc, les actions sur les postes et les paquets, les mises à jour en attente, les droits des comptes et le déploiement d’images. Regardez la portée et la date. **Sur une partie du parc** demande de vérifier les postes concernés. **Inconnu** ne suffit pas pour conclure à un refus.

Pour un droit modifié pendant la session, choisissez **Relire mes droits déclarés** ici ou dans **Configuration → Comptes**. Cette lecture demande le droit de consulter le parc ou l’administration. Une réponse valide remplace le bilan précédent et sa date. En cas d’échec, **Non relu** indique la cause et le bilan précédent reste visible. Le serveur décide de chaque demande. **Opérations concernées** mène au [répertoire des opérations](SUIVI-REQUETES.md#comprendre-un-refus-du-serveur).

### Lire une carte

Dans **Contrôles du serveur**, choisissez **Lire** sur une carte. **Tout lire** les enchaîne. Le bouton d’arrêt de la barre du bas interrompt la suite. Un tiret indique que le serveur n’a pas donné la valeur.

| Carte | Point à vérifier |
| --- | --- |
| Écart d’horloge | Comparez les heures UTC et la précision de la mesure. L’alerte commence à une minute et devient rouge à cinq minutes. |
| Licences déclarées | Contrôlez le produit, l’état, l’échéance et le nombre de postes. Une échéance à moins de soixante jours est signalée. Le numéro de licence, le titulaire et le contact restent masqués. |
| CAB manquants | Distinguez le nombre de fichiers manquants de la date et de la taille du catalogue Windows Update. Cette lecture ne télécharge aucun fichier CAB. |
| Synchronisation des dépôts | Consultez la version du fichier de synchronisation et l’activité du serveur. Ces valeurs ne permettent pas de conclure que chaque dépôt secondaire est à jour. |
| Paramètres globaux | Relevez les options communiquées par le serveur. Une valeur inconnue reste distincte d’une option désactivée. |
| Connexions refusées | Examinez les demandes non authentifiées des dernières 24 heures par compte. Vérifiez si le résultat est incomplet. |
| Administrateurs WAPT | Distinguez les comptes sans expiration, ceux avec échéance, les comptes expirés et les échéances inconnues. |

Si une carte disparaît après un refus, consultez la liste des contrôles refusés puis choisissez **Réessayer**. Vérifiez les droits, la version, l’édition de WAPT et les fonctions actives sur le serveur. Après une erreur, contrôlez la date du dernier résultat conservé. Comme pour les autres demandes Enterprise, le serveur peut activer une licence en attente lors de sa propre vérification.

### Lire les rôles WAPT 2.7

Dans **Serveur WAPT → Droits et ACL → Rôles WAPT 2.7**, choisissez **Lire les rôles**. Même si la liste est refusée, les rôles annoncés pour votre session peuvent rester visibles. La liste demande l’administration ou la gestion des comptes. Un résultat **Non reconnu** indique un nom annoncé sans définition correspondante. Il peut s’agir d’un groupe d’annuaire. WAPT 2.7 ne transmet pas le droit d’administration par un rôle.

Les rôles et les comptes de la version 2.7 se consultent en lecture seule. Les formats ont été étudiés dans les sources 2.7.0.19718. Les écritures des droits et de WADS restent bloquées sur cette version en attendant des essais sur un serveur 2.7 de test.

Sur une version 2.6.1 prise en charge, l’aperçu d’un retrait du droit d’administration compte les autres administrateurs nominatifs sans date d’expiration. Le retrait est refusé si aucun autre compte ne répond à cette condition. Un compte dont l’échéance est inconnue ne suffit pas.

Dans **Configuration → Réglages et transferts → Fonctionnalités → Serveur WAPT**, réglez séparément les contrôles, la relecture des droits, les liens vers les opérations, le bilan du compte et les rôles.

## Vérifier cette installation

Dans **Tableau de bord → État de WAPTEXT**, commencez par les lignes **À vérifier**. La carte résume le dossier local, le serveur, le client WAPT, le fichier maître, les sites et codes, les certificats et les fonctionnalités. Un tiret indique qu’une donnée manque ou qu’il n’y a rien à contrôler.

- **Corriger** ouvre l’écran concerné. Vérifiez les valeurs avant toute modification.
- **Actualiser** relit le bilan. Si la lecture échoue, l’ancien résultat et la cause restent visibles.
- **Copier le bilan** copie les états et les effectifs sans nom, code de site, adresse ou chemin. Si le fichier maître est refusé, utilisez **Copier le diagnostic** dans le bandeau, corrigez le fichier puis relancez WAPTEXT.
- Dans **Configuration → Client WAPT → Dates de fin des certificats**, contrôlez l’autorité du serveur et le certificat personnel de signature. À moins de trente jours de l’échéance, la ligne devient orange. Si un autre certificat d’autorité reste valable, le panneau l’indique.

## Lire les guides sans Internet

Ouvrez **Configuration → Réglages et transferts → Aide et nouveautés**. **Ouvrir le guide** propose l’aide de la page, les autres titres et le sommaire. Le même bouton figure dans **Raccourcis de cet écran**. Vous pouvez aussi le rechercher avec **Ctrl + K**.

Le navigateur lit les fichiers du dossier `Aide` à côté du programme. Une version différente ou un fichier manquant demande une nouvelle extraction du ZIP entier. **Voir les nouveautés** retrouve les annonces de la version même après fermeture de la carte.

## Régler les seuils du parc

Dans **Configuration → Réglages et transferts → Seuils du parc**, comparez les effectifs avant et après chaque choix. Sans relevé suffisant, le nombre reste inconnu. Pour le disque, chargez le relevé étendu. Pour l’agent, vérifiez la version de référence.

| Liste | Valeur de départ | Choix |
| --- | --- | --- |
| Contact ancien | 30 jours | De 1 à 3 650 jours |
| Inventaire ancien | 30 jours | De 1 à 3 650 jours |
| Disque presque plein | 10 % ou 10 Gio libres | De 1 à 50 % et de 1 à 500 Gio |
| Agent en retard | Tout écart | Tout écart, version corrective ou version mineure |

Le contact devient grave au-delà de trois fois le délai. Une recherche enregistrée avec une durée précise la conserve. Masquer les réglages de seuils laisse les valeurs enregistrées en vigueur.

## Vérifier les comptes et les données locales

Dans **Configuration → Comptes → Qui fait quoi**, vérifiez le compte retenu pour chaque usage. **Aucun connu** dans la colonne des blocages ne prouve aucun droit sur la ressource. La date de vérification du mot de passe vaut pour cette fenêtre. Un changement de profil ou d’usage l’efface. Avant de retirer un profil, relisez la liste des opérations qui changeront de compte. Si des aperçus attendent une décision, **Annuler** conserve le compte et les aperçus.

Dans **Réglages et transferts → Données locales de ce profil**, choisissez **Effacer…** sur une ligne. Contrôlez les éléments concernés avant de confirmer. Un reçu qui protège contre un second envoi reste en place. **Effacer relevés, notes et fichiers gardés** agit pour tous les comptes WAPT de la session Windows. Les reçus, le journal des interventions et le profil du générateur restent en place. Si vous avez choisi une durée de conservation, WAPTEXT gardera à nouveau le prochain relevé complet.

## Contrôler les sites et les codes

Ouvrez **Configuration → Sites et codes**. Le premier mode disponible s’ouvre. Choisissez **Sites et lieux** pour contrôler les codes, **Configuration portable** pour le fichier maître ou **Entreprise** pour les règles de détection.

1. Chargez le parc puis filtrez par code, coordonnées ou rattachement. Sans parc, le tiret remplace les effectifs et **Sans poste** reste grisé. **Enregistrer en CSV…** reprend les lignes affichées.
2. Contrôlez le code source, la destination et ses coordonnées. Vérifiez aussi les codes du relevé sans lieu. L’origine d’un code déterminé pendant la session peut devenir **Explicite** une fois la liste enregistrée puis rouverte.
3. Examinez les doublons proposés par nom, alias, code ou proximité géographique. Deux points distants de 200 mètres au plus peuvent correspondre à deux sites distincts. Avant de confirmer une fusion, vérifiez la fiche à garder et les codes qui lui seront rattachés.
4. Pour reprendre une liste, déposez un seul CSV, TSV ou JSON dans la zone prévue. La limite est de 250 lieux et 1,5 Mio. Associez les colonnes, lisez les refus et contrôlez l’aperçu. Une ligne refusée bloque tout le fichier. Corrigez la source puis réessayez.

### Comparer un fichier maître ou revenir en arrière

Dans **Configuration portable**, **Comparer un fichier…** permet de choisir les rubriques à reprendre. Une rubrique absente reste inchangée. La lecture seule locale ne s’importe pas. Le serveur, les règles de codes et la supervision repris s’appliquent à la prochaine ouverture.

Avant un remplacement, WAPTEXT essaie de créer une copie datée dans le dossier portable. Il en garde dix au plus, dont les cinq plus récentes. **Comparer et revenir…** ou **Annuler le dernier réglage…** montre les différences avant confirmation. Si la copie préalable échoue, un retour en arrière est bloqué. Pour un réglage ordinaire, l’avertissement indique que la copie manque.

### Contrôler le menu WAPT

Dans **Configuration → Menu WAPT**, **Comparer** et **Vérifier les sauvegardes** n’écrivent rien. Avant de confirmer **Remplacer le menu**, relisez la liste des commandes retirées. Si le menu a changé entre-temps, recommencez la comparaison.

## Choisir les fonctionnalités

Choisissez un préréglage pour remplir les cases. Comparez les listes **En attente** avant de cliquer sur **Appliquer**. **Annuler** retrouve les choix précédents.

| Préréglage | Effet |
| --- | --- |
| Lecture seule | Décoche les fonctions de modification. Le journal et les reçus restent consultables. Pour bloquer une écriture dans la fenêtre en cours, utilisez aussi la lecture seule de la barre d’outils. |
| Terrain | Garde les postes, la carte, les comptes et les envois sur une sélection. Masque notamment les campagnes, le dépôt, les droits du serveur et la supervision. |
| Supervision | Garde les tableaux, les cartes, les analyses et les lectures. Coupe les écritures et les actions sur les postes. |
| Tout activé | Rétablit les fonctions courantes. Une fonction livrée éteinte demande toujours sa propre case. |

Une case indique aussi les fonctions qu’elle masque. Rétablissez la fonction qui les commande pour les retrouver. **Copier les fonctions désactivées** copie leurs libellés sans les données du parc.

Ouvrez **Configuration → Réglages et transferts → Fonctionnalités**. Utilisez la recherche, puis décochez les fonctions à masquer. Le choix en tête de rubrique s’applique uniquement aux lignes qui correspondent à votre recherche. Effacez le filtre pour agir sur toute la rubrique. Les modifications restent en attente jusqu’à **Appliquer**. Elles prennent alors effet dans toutes les vues ouvertes, dans la **Console** et sur les appels qui contournent le bouton masqué.

- Les modes **Un poste**, **Par lot** et **Rangement OU** restent indépendants. La rubrique **Renommage** ouvre le premier mode disponible. Le même principe s’applique à **Maintenance**.
- **Retrait d’une fiche WAPT**, **Vidage du cache WAPT** et **Annuler une tâche de l’agent** sont éteints au départ. Seule leur propre case les allume. **Tout activé** les laisse éteints, comme une configuration commune plus ancienne. Voir [Agir sur un poste](AGIR-SUR-LE-POSTE.md#réglages).
- Pour conserver une vue sans son action sensible, désactivez l’action seule. Par exemple, laissez **Explorateur AD** coché et retirez **Déverrouiller un utilisateur**.
- Dans **Annuaire**, activez indépendamment la recherche LDAP avancée, l’ajout et le retrait d’un membre, le changement de mot de passe et la réinitialisation. Les trois options **Créer un groupe**, **Supprimer un groupe vide** et **Historique de session dans les fiches** sont indépendantes. Vous pouvez conserver la lecture des appartenances tout en désactivant les écritures. Voir les [contrôles avant intervention](ANNUAIRE.md#modifier-une-appartenance-directe).
- Dans **Annuaire**, réglez séparément **Groupes et membres imbriqués**, **Diagnostic des verrouillages** et **Relevés et interventions de l’annuaire**. Le dernier choix masque les consultations et les sauvegardes volontaires. Il ne supprime pas les reçus de contrôle exigés avant une écriture. **Détail des privilèges** contrôle aussi les indications de délégation sur la fiche.

- Dans **Déploiement**, vous pouvez couper séparément **Installer**, **Désinstaller**, **Auditer un paquet**, **Auditer les postes**, **Actualiser l’index** et **Mettre à niveau**. Pour conserver le suivi sans permettre la préparation des envois, décochez **Envoi des actions WAPT**.
- Si une vue est désactivée, les raccourcis vers cette vue laissent la cible et le lot en place. Désactiver **Déplacement dans l’annuaire** écarte aussi le déplacement associé à un renommage.
- **Animations** laisse la priorité au réglage de réduction des mouvements de Windows. Les raccourcis **Vues récentes et retour** ne conservent que les identifiants des vues de cette session.
- **Annuler** écarte les changements en attente. **Tout activé** puis **Appliquer** annule les choix enregistrés. L’accès aux réglages reste disponible. En cas d’échec de l’écriture, contrôlez le message et le retour aux préférences précédentes.

En mode portable, la console sauvegarde le tableau des identifiants désactivés dans `appearance.display.disabled` du fichier maître. Les packs complets JSON et ZIP le conservent avec l’affichage. Une ancienne source sans cette liste préserve le choix existant lors d’une fusion. La réinitialisation de l’affichage fournit une liste vide. Le format initial du préparateur distinct reste limité aux sites et au thème.

Pour distribuer les filtres et réglages de collecte à part, utilisez [le transfert de bibliothèque](ANNUAIRE.md#distribuer-la-bibliothèque). Le fichier peut contenir des valeurs sensibles dans ses titres et expressions. Ne le joignez pas à l’archive publique. Les filtres importés attendent toujours une demande explicite avant exécution.

Ces options incluent les contrôles de services et de réplication, le renforcement des options de compte et le retrait définitif d’un objet. **Relire un champ technique**, **Corriger les champs techniques** et **Actions possibles sur un compte** se règlent séparément. Couper **Corriger les champs de la fiche** coupe aussi les champs techniques. Décochez le retrait définitif pour conserver le diagnostic sans proposer la suppression. Désactiver le diagnostic de retrait bloque aussi la suppression. Désactiver l’état des contrôleurs bloque également les lectures de services.

**Filtres LDAP → Suivre un fichier partagé** garde le choix du fichier en mémoire pendant la session. Le blocage du partage interrompt ce suivi. **Affectations** possède son propre transfert privé de GUID. Ni le fichier suivi ni les affectations ne sont joints au ZIP de configuration.

**Espace local** commande l’ensemble des copies, campagnes, affectations, modèles de filtre, dossiers et préférences d’unité. Chaque rubrique peut aussi être masquée séparément. La désactivation conserve les données. Pour retirer une rubrique du profil Windows, utilisez **Espace local → Entretien**. Les données de cet espace et les reçus restent hors des configurations distribuées. La désactivation de **Copies hors connexion et écarts** bloque aussi le recensement et la migration. Celle de la recherche LDAP bloque la bibliothèque, le partage de filtres et les indicateurs de supervision AD. Désactiver **Entretien** suspend les nouvelles sauvegardes automatiques. Les [sauvegardes de l’espace local](ANNUAIRE.md#sauvegarder-et-restaurer-lespace) sont indépendantes de la copie du fichier maître portable.

Ces options concernent les fonctions répertoriées de l’interface. Elles ne constituent pas une politique de sécurité. Les données utilisées par plusieurs vues peuvent rester chargées. La CLI autonome, les autorisations du serveur et les délégations d’annuaire restent indépendantes. Les confirmations sensibles restent obligatoires.

## Essayer la console sans serveur

Dans **Configuration → Réglages et transferts**, choisissez **Ouvrir la démonstration**. Enregistrez d’abord votre travail et terminez les opérations en cours. Après confirmation, WAPTEXT ferme votre session et ouvre une nouvelle fenêtre. Attendez le bandeau **Données fictives, rien ne part** avant de commencer.

- Dans **Postes**, dépliez **Exercices guidés**. Filtrez les 2 844 postes fictifs puis vérifiez les lignes cochées dans **Lot**.
- Dans **Lot**, préparez des vagues ou choisissez **Voir les postes à mettre à jour**. Cochez de 1 à 50 postes, revenez dans **Lot** puis choisissez **Simuler la mise à jour**. Contrôlez les noms et le nombre de postes avant de confirmer.
- Dans **Annuaire**, cherchez **demo-0001** puis choisissez **Modifier**. Saisissez quatre chiffres fictifs. Vérifiez le numéro précédent et le nouveau dans l’aperçu. Essayez d’annuler, puis recommencez et confirmez. Contrôlez le numéro relu dans la fiche.

Les simulations portent sur la mise à jour du lot et le téléphone des comptes fictifs. La fenêtre travaille en mémoire, sans accès à WAPT, à votre domaine ni aux postes distants. Elle ne modifie ni le journal, ni les reçus, ni le coffre. **Quitter la démonstration** ferme WAPTEXT et efface les exercices. Relancez le programme pour reprendre votre travail.

Dans **Fonctionnalités → Interface**, décochez **Démonstration sans serveur** pour retirer cet accès. L’ouverture demande aussi **Postes**, **Lots** et **Annuaire**. La lecture seule interdit les deux simulations. Les réglages de planification des vagues, de mise à niveau et de correction des champs de la fiche restent respectés.

## Comparer deux vues dans la même session

Dans **Configuration → Réglages et transferts → Fonctionnalités → Interface**, cochez **Deuxième fenêtre** puis appliquez le réglage. Cette fonction est désactivée au départ, même après **Tout activé**. Elle n’est pas disponible dans la démonstration isolée.

| Depuis la console | Commande | Données affichées |
| --- | --- | --- |
| Postes | Détacher tout le parc | Le parc complet du relevé courant, par nom, jusqu’à 20 000 postes. Les filtres et les cases cochées restent dans la console. |
| Vue du poste | Détacher la fiche | Le résumé WAPT de la fiche. Il suit son UUID lors des relectures, même si vous consultez un autre poste entre-temps. |
| Suivi des opérations | Détacher le journal | Le journal des interventions déjà lu avec le filtre de famille appliqué dans la console. |

Déplacez la fenêtre sur le second écran. Une nouvelle demande remplace la vue dans cette même fenêtre. Le tableau Windows se consulte en lecture seule. La console reste le seul endroit où modifier une sélection, demander une intervention ou donner son accord.

La fiche et le parc n’affichent ni les utilisateurs ni leurs adresses IP. Une fiche absente ou devenue ambiguë et un relevé périmé entraînent la fermeture de la vue du poste. Masquer la console, changer de session ou de compte, désactiver la fonction ou fermer la fenêtre principale ferme la vue détachée. Elle ne se rouvre jamais automatiquement.

## Enregistrer dans le dossier portable

1. Lancez `WAPTEXT.exe` et ouvrez **Configuration → Sites et codes → Configuration portable**. Dans **Sites et communes**, importez votre CSV ou le JSON de lieux compatible. Dans **Codes et préproduction**, importez le fichier JSON ou TXT. L’ordre est libre. Réunissez les deux fichiers dans le même aperçu avant de sauvegarder ou d’exporter.
2. Contrôlez le [bilan de lecture de l’annuaire](#compléter-les-codes-depuis-active-directory) et **Codes des lieux**. Le bilan compte les lieux du fichier géographique qui ont un code valide. Les fiches ajoutées uniquement par la configuration restent hors du calcul. Un code vide ou désactivé (`-`) compte parmi les lieux sans code.
3. Vérifiez la colonne **Codes rattachés** et les éventuelles suppressions. Si votre dossier connaît déjà la destination, laissez le champ **Rattacher la préproduction au site** vide. Pour la changer, indiquez un autre code. **Enregistrer dans ce dossier portable** remplace la liste des sites, avec les exceptions décrites ci-dessous. Pour enrichir la liste sans retirer les autres lieux, utilisez **Configuration → Sites et codes → Sites et lieux → Importer des sites** en mode **Compléter les champs vides et les alias**.
4. Le fichier actif est `WAPTEXT-Master.json`, à côté de `WAPTEXT.exe`. La console y enregistre ensuite chaque réglage portable validé, sans réexport. Même sans import initial, le premier réglage validé crée le fichier. Le bouton d’enregistrement direct sert aux sites importés et, sur choix explicite, au serveur HTTPS actif. Les autres cases du volet de configuration servent uniquement aux copies exportées.
5. Vérifiez les rattachements sur le relevé courant. Pour distribuer la configuration, fermez la console et copiez le dossier complet sur un canal privé autorisé. Conservez les fichiers sources séparément.

### Premier import sans profil existant

Le fichier de lieux peut être un CSV à points-virgules ou un JSON avec `Settings.Cities`. Dans un CSV de villes et de sites, les identifiants peuvent être tous vides. Dans ce cas, `VilleId` indique le nom de la commune. La correspondance doit être unique. Un CSV simple avec `Site` et `Termes de détection` est également accepté. Il peut contenir `Latitude` et `Longitude`. Si les colonnes `Latitude site` et `Longitude site` existent, elles sont prioritaires. Les lignes entièrement vides d’un tableur sont ignorées. Vous pouvez aussi choisir un export de **Sites et lieux** ou un fichier maître, dont seuls les lieux sont repris. Les codes s’y appliquent comme avec un CSV. Les contacts et adresses postales restent hors du fichier maître.

### Retrouver les codes des lieux

Deux noms ou alias se correspondent sans tenir compte de la casse, des accents, des espaces ni de la ponctuation. **Île Nord** et **ile-nord** désignent donc la même fiche. En cas de doublon ou de conflit, le message cite le lieu ou le code concerné.

Chaque lieu conserve son code explicite. Pour un lieu ordinaire sans code, WAPTEXT cherche le nom ou l’un des alias dans la configuration. Il privilégie le nom exact, puis le nom identique aux accents et à la ponctuation près, puis le motif le plus précis. Si deux codes différents correspondent de cette deuxième façon, ou si le code trouvé est déjà pris, le lieu reste à vérifier. Par exemple, `Rivage *` reconnaît l’alias **Rivage Bleu**. La comparaison des motifs ignore la casse et respecte les accents. WAPTEXT ne prend jamais les initiales d’un site ordinaire.

Les motifs seuls nécessitent le fichier des lieux. Changer ce fichier relance le calcul. Si deux alias de même priorité désignent des codes différents ou si une règle attribue le même code à deux lieux, corrigez la source avant de poursuivre. Le fichier maître conserve les codes de sites et de services obtenus. Gardez les fichiers d’origine pour réappliquer les motifs lors d’un prochain import.

### Compléter les codes depuis Active Directory

Un fichier de configuration peut ne contenir que les racines de recherche des sites et quelques codes particuliers. Dans **Configuration portable**, chargez les deux fichiers dans le même aperçu. Dans **WAPTEXT Config**, sélectionnez-les puis cliquez sur **Analyser la sélection**. Vous n’avez besoin d’aucun export d’annuaire.

Sous Windows, si les racines `OUSite[].OU` correspondent au domaine du poste, WAPTEXT consulte automatiquement les unités d’organisation (OU) situées directement sous chacune de ces racines. La console tient aussi compte du périmètre défini dans le profil. La lecture utilise les droits de la session Windows et se limite à ce niveau. Elle ne modifie aucun objet dans l’annuaire. Une réponse interrompue ou un total supérieur à 4 096 OU empêche l’utilisation d’une liste partielle.

Dans la console, **Relire les OU** relance la recherche sans sélectionner à nouveau les fichiers. Pour travailler hors ligne dès le début, choisissez **Fichiers seuls** avant le chargement. **Lire les OU du domaine** réactive la recherche. Dans WAPTEXT Config, décochez **Lire les OU de sites du domaine Windows** avant l’analyse pour travailler hors ligne.

Le nombre d’OU lues peut être différent du nombre de lieux codés. Plusieurs branches peuvent contenir le même lieu, et toutes les OU ne désignent pas un site du fichier géographique. Pour vérifier le résultat de la fusion, utilisez **Codes des lieux**. Une configuration de simulation désactive la consultation de l’annuaire.

Pour une OU de site ordinaire, le code déclaré est prioritaire. Les règles `TAGS` portent sur le nom de l’OU, avec priorité au nom exact puis au motif le plus précis. À défaut, WAPTEXT lit les dernières lettres du nom de cette OU. Le paramètre `NamingConvention.Widths.Site` fixe cette largeur entre 1 et 4 lettres, avec 2 par défaut. Le suffixe doit être composé uniquement de lettres de A à Z. Le rapprochement avec les lieux utilise leurs noms et alias. Un tag exact sur le nom complet de l’OU est prioritaire sur un motif général du lieu. Si deux codes de même priorité sont possibles, vérifiez les noms et les alias avant d’exporter.

| Exemple fictif avec une largeur de 2 | Résultat |
| --- | --- |
| OU `AgenceMN` sans règle applicable | Code **MN**, même sans tiret |
| OU `AgenceMN` avec une règle exacte qui indique `QZ` | Code **QZ** |
| OU `Depot42` ou `X` | Aucun code par suffixe |
| Nom du lieu seul dans le CSV | Aucun code par suffixe |

La préproduction exige son propre code. Le calcul du suffixe exclut son OU, le nom `PREPROD`, le code de service de préproduction et ses formes `<service>_PREPROD` et `<service>_PROD_A_NOMMER`. Le rattachement au siège se vérifie séparément.

**Si l’annuaire est inaccessible** ou si le domaine diffère, consultez le bilan. L’import hors ligne conserve les correspondances établies à partir des fichiers. Les lieux ordinaires sans correspondance restent sans code. Vérifiez le compteur avant d’enregistrer. Pour compléter ces lieux, relancez l’analyse des deux sources sur un poste du domaine qui peut lire les OU. Le JSON et le ZIP conservent les codes résolus sans enregistrer les chemins d’annuaire (DN). Vous pouvez ensuite les réutiliser hors ligne. Pour actualiser les codes depuis l’annuaire, conservez vos deux fichiers sources. La console exporte le résultat affiché. WAPTEXT Config refait l’analyse avant l’export et demande une nouvelle vérification si le résultat a changé.

### Rattacher la préproduction au siège

WAPTEXT utilise d’abord le lien fourni par la configuration ou déjà enregistré pour la même préproduction. En son absence, l’import des deux sources recherche un seul lieu dont le nom ou l’un des alias correspond exactement à **Siège**, **Siège social** ou **Maison mère**, sans distinction de casse ni d’accents. Un numéro de service ne désigne jamais le siège.

- Si ce lieu a un code, WAPTEXT le conserve.
- Sinon, si le parc est chargé et que l’OU des postes de ce lieu donne un code unique, WAPTEXT l’utilise.
- À défaut, WAPTEXT prend le début du nom du lieu sur la même longueur que le code alphabétique de préproduction, avec un minimum de deux lettres. Ce préfixe doit être unique parmi les noms et alias des autres fiches. Cette convention est propre à WAPTEXT. Contrôlez le résultat dans l’aperçu.
- Si le siège identifié et codé reçoit déjà d’autres codes, l’import des deux sources ajoute la préproduction à sa liste et conserve les autres rattachements fournis. Un code désactivé, une liste explicitement vide ou pleine, plusieurs sièges ou un conflit empêchent la déduction. Si besoin, indiquez une autre destination. Le programme ne fabrique pas les codes des autres lieux.

Exemple fictif, à tester sans fichier maître. Importez ce CSV avec la configuration JSON qui suit.

```csv
Type;Id;VilleId;Nom;Alias;Latitude;Longitude
Ville;;;Village;;;
Site;;Village;Lilas;Campus|Siège;46.5;2.5
Site;;Village;Atelier Ouest;Rivage Bleu;46.7;2.1
Site;;Village;Montagne;Alpage;46.8;2.2
```

```json
{
  "CONF": [{"PreprodSite":"004"}],
  "TAGS": [{"Site":"004_PREPROD","Tag":"ZX"}, {"Site":"Rivage *","Tag":"QZ"}],
  "NameCatalogue": [{"Site":"QZ","Service":"024"}]
}
```

L’aperçu indique **Codes des lieux · 2 sur 3**.

| Lieu | Résultat attendu |
| --- | --- |
| Lilas | L’alias **Siège** désigne la destination. Le préfixe unique donne **LI** et la colonne **Codes rattachés** contient **ZX**. |
| Atelier Ouest | L’alias **Rivage Bleu** correspond au motif. La fiche reçoit le code **QZ** et le service **024**. |
| Montagne | Aucun nom ni alias ne correspond. La fiche reste sans code. |

La préproduction et le siège restent deux fiches distinctes. Vérifiez la ligne du siège dans **Avec rattachements**. Quand le code technique y figure, il n’y a rien à associer pour ce lien. La rubrique **Associations manuelles** sert à fusionner deux descriptions du même lieu. Le fichier maître conserve le code LI et la liste `linkedCodes` contenant ZX sur le lieu Lilas. Après enregistrement dans le dossier portable, retirez seulement l’alias Siège de la ligne Lilas et réimportez les deux fichiers. Le profil actif permet de retrouver la destination pour le même code ZX. Vérifiez aussi l’ordre inverse des deux fichiers dans un dossier vierge.

### Faire un essai

Les deux exemples [cartographie.csv](../Atelier/Exemples/cartographie.csv) et [parametres.txt](../Atelier/Exemples/parametres.txt) sont fictifs. L’alias Campus rattache le code ZA à Atelier / Est. L’aperçu indique **Codes des lieux · 1 sur 2**. Atelier / Est est en préproduction. Son service de préproduction est **004** et son service au catalogue **015**. Les zéros initiaux sont conservés.

Le référentiel accepte 250 sites au maximum, dont un seul désigné pour la préproduction. Les correspondances ambiguës sont refusées. **Changer le fichier** remplace une source et **Retirer** l’enlève. Une erreur laisse la sélection précédente intacte.

### Comprendre le rattachement automatique

La console et l’atelier lisent le JSON de configuration directement ou dans son enveloppe d’export reconnue de schéma 1, avec une version renseignée et un objet `configuration`. Dans ce second cas, conservez l’enveloppe d’origine. Son empreinte déclarée ne garantit pas sa provenance. Utilisez des sources de confiance. Un fichier `WAPTEXT-Sites-1` peut aussi fournir directement les listes `linkedCodes`.

- `OUSite` indique les racines de recherche et `V2DirectorySites` déclare les sites explicites. Les entrées de `TAGS` associent un nom ou un motif de site (`Site`) à un code (`Tag`). L’import accepte aussi l’export du référentiel de codes de schéma 1, avec les couples `pattern` et `code` dans `sites` et les services dans `services`. Si une fiche porte un `Code` explicite, un autre code trouvé sur un de ses alias peut lui être rattaché. Sans destination certaine, les codes concurrents sont refusés.
- `OUBase` peut désigner l’unité `PREPROD`. Dans `CONF`, `PreprodSite` est un **code de service**. Avec le service fictif `001`, les libellés de tag `PREPROD`, `001`, `001_PREPROD` et `001_PROD_A_NOMMER` peuvent préciser le code de site. Ils doivent s’accorder. À défaut de code explicite ou de tag littéral, les motifs techniques avec jokers sont évalués sur les alias de préproduction et doivent donner un seul code. `NameCatalogue` et `ReferenceData.ServiceLabels` fournissent les codes de services sans les libellés.
- Sans unité de préproduction déclarée, une fiche existante peut être réutilisée si son libellé, son alias ou son code identifie la préproduction sans ambiguïté. Plusieurs fiches candidates bloquent l’import.
- Quand l’unité de préproduction possède un code de site, il rejoint le premier site déclaré et codé en remontant son chemin d’annuaire. Une unité intermédiaire sans code est ignorée. Une unité voisine, un nom ressemblant ou un service partagé ne créent aucun lien. Les chemins, les scripts et les règles à jokers restent exclus du fichier maître.

Exemple fictif à importer seul dans **Codes et préproduction**. La fiche de préproduction garde son code BB. Le site AA reçoit BB dans sa colonne **Codes rattachés**.

```json
{
  "V2DirectorySites": [{"Name":"Centre","Code":"AA","OU":"OU=Centre,DC=example"}],
  "OUBase": [{"Nom":"PREPROD","OU":"OU=Essai,OU=Centre,DC=example"}],
  "CONF": [{"PreprodSite":"001"}],
  "TAGS": [{"Site":"001_PREPROD","Tag":"BB"}]
}
```

### Réimporter sans perdre le rattachement

Supposons que le dossier portable ait déjà enregistré **BB → AA**. Vous recevez un CSV actualisé et un fichier de codes qui identifie BB comme préproduction sans indiquer son parent. Importez les deux fichiers dans n’importe quel ordre. **Codes rattachés** indique BB sur la ligne AA et le formulaire précise quand le lien vient du dossier portable. Vous pouvez directement exporter le JSON ou le ZIP, sans ressaisie ni sauvegarde préalable.

Un rattachement que vous avez retiré dans **Sites et lieux**, en totalité ou en partie, ne revient pas à l’import suivant, y compris dans **Configuration portable**. Pour le rétablir, passez par la fiche du lieu, par le choix de destination proposé dans la même vue ou par **Rattacher la préproduction au site**. Un retrait total enregistré avant la 3.5-24 n’a pas laissé de trace. Contrôlez alors **Codes rattachés** avant de valider.

La reprise est limitée au même code de préproduction. Une destination fournie par la source ou choisie à la main est prioritaire. Une liste `linkedCodes` fournie remplace les anciennes valeurs. Lors du rapprochement des deux sources, le siège unique peut également recevoir la préproduction comme décrit ci-dessus. Une liste explicitement vide reste vide. Un conflit de codes, un alias ambigu, une chaîne ou une boucle empêche la création d’un lien incertain.

| Action | Contenu des sites |
| --- | --- |
| **Exporter une copie ailleurs…** ou **Créer le ZIP…** avec des sources | Les fiches importées et le lien retrouvé. Le programme cherche AA par son code puis par un libellé ou alias unique sur une fiche sans code. Si la fiche manque, il crée une destination minimale. Il laisse de côté les autres liens, les anciens services et les anciennes coordonnées du dossier. |
| **Enregistrer dans ce dossier portable** avec des sources | La liste est remplacée. Les rattachements omis pour un même code de destination restent en place. Lorsque BB seul est réimporté, la fiche AA connue peut être reprise avec ses coordonnées. Contrôlez les suppressions avant validation. |
| Copie sans source sélectionnée | Cochez **Sites actuels** pour exporter le référentiel actif et ses rattachements. |

Si aucun parent n’est connu, le champ facultatif **Rattacher la préproduction au site** permet d’indiquer une destination. Pour la mémoriser dans ce dossier, enregistrez le premier import dans le fichier actif. Une copie exportée dans un autre dossier laisse ce fichier inchangé. Le seul numéro du service ne permet pas de retrouver la destination.

## Créer une copie et la retrouver

Dans **Configuration portable**, cliquez sur **Exporter une copie ailleurs…**. Dans **Enregistrer sous**, gardez le nom prérempli `WAPTEXT-Master.json` et choisissez un dossier où ce fichier est absent. Si la console fonctionne sans marqueur ni fichier portable actif, la commande s’appelle **Exporter la configuration…**. La copie laisse le dossier actif inchangé.

Pour un transfert partiel, ouvrez **Autres réglages et export ZIP → Préparer un ZIP avec fichiers séparés**. Vérifiez le contenu puis cliquez sur **Créer le ZIP…**. La console propose le nom requis `WAPTEXT-Configuration.zip`. Cette archive privée contient le fichier maître, les rubriques exportées séparément et leurs empreintes. Les exports de **Sites et lieux** et de **Réglages et transferts** proposent respectivement `WAPTEXT-Sites.json` et `WAPTEXT-Affichage.json`.

Pour ces quatre exports, la console ferme le fichier, le relit et compare les octets au contenu préparé. **Fichier enregistré et vérifié** indique le chemin complet et la taille en octets. Sélectionnez le chemin pour le copier ou cliquez sur **Ouvrir le dossier** pour retrouver la destination dans l’Explorateur. Une annulation ou un échec retire la confirmation précédente. En cas d’erreur de relecture, contrôlez le fichier avant de le réutiliser. L’export refuse d’écraser un fichier existant. L’enregistrement automatique du fichier actif reste distinct de ce parcours.

## Préparer un nouveau fichier avec l’atelier

Ouvrez `Config/WAPTEXT-Config.exe`, choisissez **Fichiers** ou **Dossier**, puis **Analyser la sélection**. Résolvez les conflits et cliquez sur **Créer WAPTEXT-Master.json**. Gardez le nom prérempli dans **Enregistrer sous**. La zone **Fichier relu et vérifié** affiche le chemin et la taille. **Ouvrir le dossier** sélectionne le fichier dans l’Explorateur. Fermez la console avant de placer le JSON à côté de `WAPTEXT.exe`, à la racine du dossier portable.

**Fichiers** ouvre le sélecteur Windows de Config. Utilisez Ctrl pour choisir plusieurs documents ou cliquez à nouveau sur **Fichiers** pour en ajouter. **Dossier** propose les sources sans les cocher. Sélectionnez seulement celles à analyser. **Reprendre les choix** ouvre le fichier de décisions préparé auparavant. Si vous cliquez sur **Annuler**, la sélection et l’aperçu restent intacts.

Choisissez des fichiers ordinaires dans un dossier local, sans lien ni jonction. La limite est de 32 fichiers cochés, 2 Mio par fichier et 6 Mio au total. Avant l’export, Config relit les sources cochées. Si elles ont changé, relancez l’analyse et vérifiez le résultat.

Conservez l’atelier dans le sous-dossier `Config` de la distribution. Pour retrouver un lien absent des sources, l’atelier vérifie le marqueur `WAPTEXT.portable` puis lit la rubrique des sites de `WAPTEXT-Master.json` à la racine. Il accepte les formats 1 à 3. Il ne consulte pas le profil Windows, les valeurs communes de la machine ou un ZIP de sauvegarde. Sans marqueur ou sans fichier maître, l’atelier ne reprend aucun rattachement du dossier.

Dans **Vérification**, cliquez sur le nombre de lieux **sans code** pour examiner uniquement les lieux du fichier géographique concernés. Ce raccourci efface la recherche et les autres filtres. Décochez **Sans code** pour revenir à la liste complète. Coché directement, ce filtre inclut aussi les fiches sans code provenant de la configuration.

Dans l’aperçu, **Avec rattachements** affiche les destinations. La recherche accepte aussi un code rattaché. Après un choix manuel, relancez **Analyser la sélection** avant l’export. Pour corriger la destination, modifiez le code ou cliquez sur **Retirer le choix**, puis relancez l’analyse. L’atelier contrôle les sources et les choix avant chaque export.

Le JSON et le ZIP de l’atelier contiennent le même fichier **WAPTEXT-Master-1**, avec les sites, leurs rattachements, les services, la préproduction et le thème choisi. La console prend aussi en charge les formats 2 et 3. Pour conserver les règles de lecture, les widgets et les tableaux de supervision d’une configuration avancée, utilisez **Configuration → Sites et codes → Configuration portable** dans la console. Si vous voulez aussi garder les lieux absents du nouvel import, utilisez **Configuration → Sites et codes → Sites et lieux → Importer des sites → Compléter les champs vides et les alias**. Sauvegardez toujours le fichier actif avant de le remplacer par une configuration préparée séparément.

## Vérifier le chargement

Dans le dossier de l’application, lancez `waptext-cli.exe --config` ou `waptext-cli.exe --json --config`. La réponse indique l’origine, le nombre de sites, de sites en préproduction et de widgets portables, sans leur contenu. Un fichier refusé donne le code 4. Le bas de **Configuration portable** indique aussi la source active.

| Ordre | Source | Portée |
| --- | --- | --- |
| 1 | `WAPTEXT-Master.json` près du programme | Les sites fournis, les règles de lecture des codes et les rubriques d’affichage prennent la priorité et sont mis à jour automatiquement à chaque modification validée. |
| 2 | `WAPTEXT-Configuration-3.5-2.zip`, puis `WAPTEXT-Configuration.zip` au même endroit | Compatibilité avec les packs privés. Lecture du fichier maître à la racine. Le premier enregistrement crée `WAPTEXT-Master.json` sans modifier l’archive. |
| 3 | `WAPTEXT.portable` au même endroit | Marqueur inclus dans le ZIP portable neuf. Le premier réglage enregistré crée automatiquement `WAPTEXT-Master.json` à côté de `WAPTEXT.exe`. |
| 4 | `%ProgramData%\WAPTEXT\WAPTEXT-Master.json` | Valeurs communes par défaut en lecture seule. Les choix du profil Windows restent prioritaires. Réservez l’écriture aux administrateurs. |

La recherche s’arrête au premier fichier présent, y compris si sa validation échoue. La console affiche alors le motif dès le lancement. Contrôlez le fichier signalé avant de relancer. Le lecteur accepte les formats 1 à 3 et limite le JSON à 1 Mio. Il refuse les chemins réseau, les liens, les fichiers ambigus et les champs inconnus du format maître. Un dossier de démarrage différent ne modifie pas la recherche.

**Sauvegarde directe et sécurité d’écriture.** En mode portable, chaque modification validée (thème, indicateurs du panorama, filtres transférables, widgets transférables, tableaux de supervision et présentations, référentiel des sites, règles de lecture des codes ou application directe dans **Configuration portable**) remplace atomiquement `WAPTEXT-Master.json` à côté de `WAPTEXT.exe`. Si l’écriture échoue (support en lecture seule, droits insuffisants ou modification concurrente), le fichier précédent reste intact et l’interface rétablit le dernier état enregistré. Un aperçu de lieux ou de réglages reste affiché avec la cause du refus. Vous pouvez le confirmer de nouveau sans reprendre l’import. Dans **Supervision**, le tableau choisi reste consultable pendant la session. Pour revenir au profil Windows local, fermez la console, retirez les fichiers portables (`WAPTEXT-Master.json`, archives et `WAPTEXT.portable`) et relancez-la.

## Vérifier le site métier

En mode automatique, un nom court formé de P, S ou V, six chiffres, deux lettres de site, trois caractères alphanumériques de service et trois chiffres de série fournit le site. Un nom court et un nom DNS contradictoires invalident cette lecture. L’unité et le site AD restent des sources de repli. **Configuration → Sites et codes → Entreprise** permet de choisir une autre règle. Les contrôles d’écriture de l’annuaire restent séparés.

**Pour regrouper des codes**, ouvrez **Configuration → Sites et codes → Sites et lieux**, puis **Modifier** sur le site de destination. Renseignez **Code site**, puis les **Codes rattachés à ce site**, séparés par des espaces ou des barres verticales. Vérifiez l’aperçu et confirmez. Le relevé courant est mis à jour immédiatement. Chaque code comprend 1 à 8 lettres ou chiffres. Un site accepte jusqu’à 32 codes sources. Un code source peut conserver sa propre fiche géographique. Pour reprendre ces règles depuis un fichier de sites, choisissez **Compléter les champs vides et les alias** avant **Importer des sites**. Les coordonnées déjà renseignées sont conservées.

Exemple fictif d’une règle ajoutée dans un fichier de sites.

```json
{
  "format": "WAPTEXT-Sites-1",
  "places": [
    {"label":"Site Alpha","town":"","aliases":[],"code":"AA","linkedCodes":["BB"],"lat":null,"lon":null}
  ]
}
```

Dans **Postes**, `site:AA` exige le site métier exact AA, y compris les postes rattachés depuis BB. `sitenom:AA` exige le code AA extrait du nom avant rattachement. Combinez `site:AA sitenom:BB` pour contrôler les postes de ce site portant BB dans leur nom. Les colonnes **Code du nom**, **Origine du site** et **Écart de site** permettent de vérifier chaque résultat. Un code ne peut avoir qu’une destination. Les chaînes et les cycles sont refusés.

Dans [**Sites et carte**](CARTE.md), la liste s’ouvre en premier. Les compteurs du site donnent accès aux fiches ou aux seuls postes avec signal. **Lot** prépare la sélection filtrée. La carte utilise le même périmètre. Elle s’ouvre hors ligne. Pour masquer les options en ligne, décochez **Plan IGN et photos aériennes en ligne** dans **Réglages et transferts → Fonctionnalités → Parc**. Le contrôleur refuse alors le téléchargement d’un fond. L’accès à **Carte** reste indépendant de cette option. Après actualisation, un groupe transféré à **Postes** reste fermé avec zéro fiche. Choisissez **Rouvrir le groupe** pour retrouver les mêmes postes avec leurs valeurs actuelles, ou **Revenir au parc complet**.

### Gérer la liste et les coordonnées

Chaque en-tête trie les lignes. Le second clic inverse le sens. **Postes** se trie par nombre et les coordonnées par latitude puis longitude. Les valeurs absentes restent à la fin. Le tri conserve le brouillon en cours et laisse intact l’ordre du fichier.

**Modifier** déplie une fiche sous le lieu choisi. Si son code vient de l’OU, le champ vide affiche le code automatique en indication. **Dupliquer** prépare une fiche avec la commune et les coordonnées du lieu. Saisissez un nom distinct, puis choisissez un code ou laissez le champ vide pour la détection par OU. Pour éviter les conflits, la copie ne reprend ni les identifiants, ni les alias, ni le type ni les liens.

**Importer des sites** accepte aussi les deux fichiers l’un après l’autre, dans l’ordre de votre choix et dans la même session. Importés en premier, les codes attendent les lieux et l’aperçu suivant montre le résultat réuni. Abandonner l’aperçu des codes, corriger une fiche entre les deux fichiers ou changer de compte les oublie. Il suffit alors de les importer de nouveau. Les motifs ne sont pas enregistrés dans le référentiel.

**Supprimer** montre combien de postes sont associés et combien de liens portés par ce lieu vont disparaître. Les compteurs de l’aperçu montrent la situation proposée. **Annuler** laisse le fichier intact. **Confirmer la suppression** retire la fiche du référentiel sans supprimer de poste ni modifier WAPT ou l’annuaire. Pendant la session, **Revoir la version précédente** permet de vérifier puis rétablir le dernier état enregistré avant cette modification. Conservez une copie privée pour les restaurations ultérieures.

**Code site** suffit pour la localisation. La fiche de lieu ne demande aucun code service. Les services importés restent disponibles dans le fichier portable. Si vous changez le type d’une préproduction en site ordinaire, le service propre à la préproduction est retiré. Vérifiez le détail des différences avant de confirmer.

Pour compléter les coordonnées, deux possibilités existent.

1. Saisissez directement la latitude et la longitude. Le calcul de la carte locale fonctionne hors connexion.
2. Ouvrez **Chercher sur Google Maps**. Dans **Adresse publique à envoyer**, saisissez seulement une adresse publique. Évitez les noms internes, identifiants et noms de postes. **Ouvrir Google Maps** lance la recherche dans le navigateur par défaut. Faites un clic droit sur le point voulu puis cliquez sur les coordonnées pour les copier. Dans WAPTEXT, collez la paire dans **Coordonnées à coller** et cliquez sur **Remplir les champs**. Vérifiez le point avant **Vérifier les changements** et **Confirmer les changements**.

La recherche utilise une [URL Google Maps](https://developers.google.com/maps/documentation/urls/get-started) avec pour seul contenu saisi la recherche que vous avez validée. WAPTEXT ne consulte pas le presse-papiers en arrière-plan et ne transmet pas le référentiel. La recherche peut figurer dans l’historique du navigateur.

### Préproduction détectée mais encore hors carte

WAPTEXT distingue la détection du code et la localisation. La mention **Préproduction** indique que le rôle du site est reconnu. Un lieu sans coordonnées propres a besoin d’une destination géolocalisée pour placer ses postes.

1. Ouvrez **Configuration → Sites et codes → Sites et lieux**. Pour une ancienne configuration sans destination, le panneau propose les sites qui ont un code et des coordonnées. Un siège unique reconnu est présélectionné. Si l’OU fournit son code, celui-ci est utilisé en priorité. Vérifiez le nom du lieu.
2. Cliquez sur **Vérifier le rattachement**. Lisez les effectifs proposés et la liste hors carte. Le fichier reste intact pendant cette vérification.
3. Choisissez **Confirmer les changements**. Le lien rejoint les autres codes de la destination dans le fichier portable. Aucune ressaisie des coordonnées ni réimportation nécessaire.

La ligne du code source indique la flèche vers sa destination, le nombre de postes déjà comptés sur cette destination et les coordonnées utilisées. La colonne **Postes** de la source reste à zéro pour éviter les doubles comptes. Le formulaire de la source conserve ses propres coordonnées éventuelles. Si la destination est elle-même sans coordonnées, corrigez sa fiche. Un autre code ou un libellé ressemblant à la préproduction reste indépendant.

### Contrôler les postes sans coordonnées

L’aperçu recalcule les effectifs sans toucher aux fiches du parc. Après confirmation dans **Sites et lieux** ou enregistrement direct d’un import dans **Configuration portable**, le code d’origine de chaque poste est réévalué avec les nouveaux liens. Le bandeau et **Afficher dans Postes** utilisent cette même règle. Un poste rattaché reste hors carte si sa destination n’a pas de coordonnées valides. Une copie exportée ailleurs ne modifie aucun rattachement actif.

Le relevé garde ses références et ses sélections. Un filtre sur un ancien code peut donc ne plus renvoyer de résultat. Les postes masqués ne sont pas ajoutés aux cibles. Préparez à nouveau les vagues si les codes des postes concernés changent. Une campagne existante conserve ses cibles et ses vagues de simulation, avec un avertissement.

## Réglages facultatifs

Dépliez **Autres réglages et export ZIP** pour ajuster les rubriques. L’apparence, les graphiques, les filtres compatibles et la lecture des codes de sites sont proposés par défaut. Les widgets transférables sont proposés si le compte actif en possède. Le format 3 les transporte sans identité. Les résultats des rapports restent exclus. L’adresse HTTPS du serveur est facultative et exige un choix explicite. Le profil de connexion existant est conservé. En l’absence de profil et de serveur détecté, validez l’adresse suggérée avant la connexion.

**Gardez les exports privés.** Le JSON et le ZIP ne sont pas chiffrés. Les libellés, les coordonnées, les codes, les références de paquets et l’adresse du serveur choisie peuvent être confidentiels. Contrôlez-les avant diffusion. Comptes, mots de passe, certificats, clés, droits, historique et scripts ne font pas partie des rubriques exportables. Les empreintes du ZIP servent à vérifier les octets. Distribuez le dossier préconfiguré uniquement sur un canal interne autorisé.

## Transférer les tableaux et les présentations

Dans [**Parc → Supervision**](SUPERVISION.md), la validation d’un tableau et l’enregistrement de sa présentation mettent à jour la rubrique `supervision` du fichier maître au format 3. Les personnes qui utilisent le même dossier portable retrouvent la même composition. Chacune consulte les données accessibles à son compte. Hors mode portable, la console conserve les tableaux dans le profil Windows, séparément pour chaque serveur et chaque compte WAPT.

1. Dans **Configuration → Sites et codes → Configuration portable**, dépliez **Autres réglages et export ZIP**. La case **Supervision et présentations, titres inclus, sans relevés** apparaît cochée quand une composition est enregistrée. Décochez-la pour exclure les tableaux de la copie.
2. Si un tableau utilise des épingles, connectez-vous au compte concerné et cochez aussi **Widgets transférables** quand la case est proposée. La composition conserve une référence à chaque épingle. Sur le poste destinataire, vérifiez les sources dans **Tableau de bord → Mes widgets** et rechargez les rapports nécessaires.
3. Créez la copie JSON ou le ZIP. Dans les deux cas, les compositions se trouvent dans `WAPTEXT-Master.json`. Le fichier d’affichage séparé ne suffit pas à les transférer. Pour les retrouver, placez le fichier maître à la racine du dossier portable de destination après avoir sauvegardé son éventuelle configuration.

La composition conserve les titres, les sections, les paramètres des widgets, les seuils, les placements, les textes, les notes de widgets et les notes de l’orateur. Les relevés du parc et les résultats des rapports restent hors de la configuration. N’inscrivez aucun secret dans ces champs. Les documents créés par **Exporter** dans une présentation contiennent les chiffres du relevé. Conservez-les séparément dans un emplacement protégé.

La rubrique `supervision` passe en **version 2** si un tableau contient un texte, une carte, des notes, un nouveau widget, une règle composée ou un seuil avancé. Le fichier maître reste au format 3. Une ancienne version de WAPTEXT conserve cette rubrique sans l’ouvrir. Les [résumés quotidiens, les versions précédentes et les correspondances anonymes](SUIVRE-ET-PRESENTER.md) restent sur le PC.

## Retrouver un client installé ailleurs

1. Dans **Client WAPT**, cliquez sur **Actualiser**. WAPTEXT consulte le chemin du service local, puis la valeur `InstallLocation` de `wapt_is1` dans les deux vues du registre machine. Il essaie ensuite les dossiers usuels. Cette lecture fonctionne aussi lorsque le service est arrêté. Les erreurs d’accès et les chemins refusés sont distingués d’une absence de client.
2. En cas d’installation hors des emplacements détectés, cliquez sur **Choisir wapt-get.exe…**. Sélectionnez le fichier original sur un disque local. Windows doit pouvoir vérifier sa signature. Les partages, les lecteurs réseau, les jonctions et les raccourcis sont refusés. Le choix reste en mémoire pour cette session. Une modification du fichier impose une nouvelle sélection.
3. **Vérifier la version et les commandes** appelle uniquement `--version` et `--help`. Une version inconnue ou trop ancienne peut expliquer l’indisponibilité des actions signées. La présence de `trigger-action` et `list-hosts` ne prouve ni le droit d’agir, ni la validité d’un certificat.
4. Si nécessaire, relancez la détection du profil de connexion. WAPTEXT peut retrouver le fichier de configuration de l’agent à côté du client. Vérifiez le serveur et les certificats avant toute connexion. Le profil déjà enregistré conserve la priorité. **Revenir à la détection** oublie le choix manuel.

Le nom de l’exécutable est imposé par le sélecteur. Aucun parcours du disque ni exécution à partir du dossier courant. La détection utilise les conventions de [localisation de l’installation Windows](https://www.wapt.fr/apidoc/wapt-2.6/windows/_modules/setuphelpers_windows.html#get_app_install_location) et de [configuration de l’agent](https://www.wapt.fr/fr/doc-2.6/wapt-advanced-configuration.html).
