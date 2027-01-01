# Suivre un paquet et construire une requête

## Où regarder pendant une installation

Depuis **Lots et vagues**, ouvrez le suivi de l’étape ou celui d’une ligne du bilan. Depuis **Postes**, un clic droit donne accès à **File et journaux WAPT**. Depuis la fiche **Paquets WAPT**, le lien **Journal** cible le paquet choisi. Les volets Service WAPT et Journaux ouvrent le même panneau.

| Information | Provenance | Comment la lire |
| --- | --- | --- |
| Vérification, tentative d’envoi et bilan | Processus local du client WAPT | Une demande transmise peut encore échouer sur le poste. La lecture de la file attend la libération du client. |
| En cours, en attente, en erreur, terminées, annulées | Réponse de l’agent relayée par le serveur | L’identifiant, l’état, la progression, les dates et les extraits disponibles concernent le poste entier. Une tâche non identifiée reste sans rattachement à un paquet. |
| File en direct inaccessible | Dernière remontée du serveur | Contrôler la date et les compteurs. Une liste absente ou incomplète ne vaut jamais zéro. |
| Journaux d’installation et d’audit | Relevé des paquets du poste | Filtrer par nom et par état d’audit. Déplier la ligne pour comparer l’installation et le dernier audit de cette version. Un état OK ancien peut précéder la demande courante. |
| Changements observés | Session du panneau de suivi | Les 80 derniers changements sont conservés en mémoire pour le poste actif. La fermeture ou le changement de cible efface la liste. |

Le suivi interroge un seul UUID parmi les fiches de l’étape. L’intervalle proposé est de 10 secondes après la réponse précédente. Vous pouvez choisir 20, 30 ou 60 secondes. **Pause** suspend les lectures suivantes. **Actualiser** redemande une lecture immédiate. La fermeture et le changement de session invalident les réponses tardives. Le panneau ne relance et ne purge aucune tâche. **Vérifier la file** relit six points quand rien n’avance, et l’[annulation d’une tâche](DEPLOYER.md#annuler-une-tâche) existe, coupée au départ. Un retour vers **Débloquer** exige ses propres vérifications.

La lecture des tâches passe par le serveur HTTPS configuré. Certains agents, notamment la distribution 2.6.1 étudiée, exigent une demande signée. Activez volontairement **Signer les lectures de file** si votre environnement l’autorise. Cette option vaut pour le suivi ouvert et se réinitialise à la fermeture. Elle demande au client WAPT local de signer uniquement la consultation de la file. Elle utilise le profil externe, un certificat PEM local et une clé accessible au client sans saisie interactive. Le moteur vérifie l’exécutable local, l’UUID, l’action, le délai et la chaîne publique. Un moteur absent, non vérifiable par Windows hors ligne ou incomplet, une clé verrouillée et un refus de l’agent peuvent empêcher cette lecture. La signature sur un vrai client reste à qualifier. En cas d’indisponibilité, le panneau propose le relevé serveur. Réessayez la liaison avec **Actualiser**.

**Dernier audit** utilise le même relevé que l’installation. Chaque extrait reste attaché à sa ligne de paquet, même si plusieurs versions portent le même nom. L’état et la date de l’audit peuvent être plus anciens que l’installation affichée. Le filtre **Extrait d’audit disponible** retient les lignes comportant du texte publiable. Le filtrage est local et ne déclenche aucun audit. Le [guide WAPT 2.7](https://www.wapt.fr/fr/doc-2.7/wapt-console-usage.html) décrit les deux sorties sous les intitulés *Log install* et *Last Audit Output*.

Les journaux sont des extraits filtrés. Le moteur accepte des formes reconnues, limite la taille et écarte les textes libres de scripts, paramètres, identifiants et chemins non admis. Une sortie entièrement écartée peut apparaître comme indisponible. Le suivi limite chaque journal à 40 lignes reconnues et chaque projection à 64 Kio de texte. Les installations sont servies en premier et les audits utilisent le solde de cette même enveloppe. Les historiques d’agent affichent jusqu’à 100 éléments par liste et le relevé des installations jusqu’à 2 048 entrées. L’heure de consultation et la date du relevé ont des sens différents. Les sorties ne sont pas ajoutées au journal de diagnostic.

## Journal des interventions

**Déploiement → Suivi** garde un journal daté, sous les reçus de la session. Chaque ligne donne l’heure de la demande, la famille (Annuaire, WAPT, Windows), l’opération, le nombre de postes, la décision, le résultat et un motif court.

- Décisions : Préparée, Confirmée, Annulée, Refusée, Expirée.
- Les pastilles **Toutes**, **Annuaire**, **WAPT** et **Windows** filtrent la liste et donnent le nombre de lignes.
- **Enregistrer le journal** produit un fichier texte avec le filtre choisi. Il ne contient aucun nom de poste, de compte ou de paquet.
- L’accord est écrit avant l’opération. Une ligne « Confirmée · Fin inconnue » signale un programme fermé pendant l’opération, ou une opération encore en cours dans une autre fenêtre.

### Réglages

**Durée de conservation** propose cette session seulement, 7, 30, 90 jours ou un an. Le choix de départ est 30 jours. Raccourcir la durée ou choisir **Effacer le journal** annonce le nombre de lignes perdues et demande confirmation.

Avec **Cette session seulement**, rien n’est écrit sur le disque et les lignes disparaissent à la déconnexion. Avec une durée en jours, le journal reste après la déconnexion.

### Limites

- Le journal garde au plus 1 500 lignes. Les plus anciennes partent d’abord.
- Il est personnel : un profil Windows, un journal. Ce n’est pas une preuve opposable, son propriétaire peut l’effacer.
- Il ne contient jamais le texte d’une erreur. Le motif vient d’une liste fermée, par exemple « Accès refusé », « Changé depuis la préparation » ou « Lecture seule activée ». « Autre motif » renvoie au message affiché au moment de l’action.
- Une boîte de confirmation WAPT refermée s’inscrit « Annulée · Fermée sans confirmation » à la préparation suivante, à l’ouverture de cet écran ou à la déconnexion. Sinon la ligne passe à « Expirée » au bout de trois minutes.
- Une question refermée par son compte à rebours s’inscrit « Expirée ». Un refus cliqué dans la dernière seconde aussi.
- Les lectures n’y figurent pas.
- Si le profil Windows refuse l’écriture, les lignes restent en mémoire et l’écran le dit. Un journal illisible n’est jamais remplacé sans **Effacer le journal**.

La case **Journal des interventions** (Fonctionnalités, section Déploiement) cesse d’écrire et cache la carte. Les lignes déjà gardées restent dans le profil et réapparaissent si la case est cochée de nouveau.

## Trouver une opération ou un rapport

Dans **Analyse du parc → Requêtes serveur**, ouvrez **Répertoire**. Le changement d’onglet ne lance aucune lecture.

- Les cinq lectures du tableau sont Inventaire, Catalogue, Déploiement, Par poste et Rapport. Choisir une source prépare ses paramètres. **Exécuter** lance la lecture.
- Après authentification, la console demande une fois les titres et identifiants accessibles avec ce compte. **Rapport**, **Ajouter un widget** et les indicateurs épinglés de **Supervision** partagent le même répertoire. Il est effacé à la déconnexion. Une actualisation du parc ne relance pas les rapports.
- **Rapports du serveur** relit la liste sur demande. Filtrez par titre ou numéro. Un numéro atypique peut être visible sans être exécutable. Les raccourcis locaux avant connexion ne décrivent pas la liste du serveur.
- **Titre absent** signifie qu’aucun titre n’a été communiqué. **Titre masqué** indique que la console a écarté un libellé inexploitable ou potentiellement sensible. Les numéros restent visibles. Le bilan se trouve près de la liste. Une erreur 403 indique un refus du serveur. Vérifiez alors les droits Reporting du compte. L’inventaire reste consultable.
- Le répertoire hors ligne décrit 236 couples méthode et chemin, sur 160 chemins de sept modules de la [distribution WAPT 2.6.1.17896](https://wapt.tranquil.it/wapt/releases/wapt-2.6.1.17896-40b01e60/). Il comprend 111 GET, 86 POST, 32 HEAD explicites et 7 DELETE. Il décrit aussi la [distribution WAPT 2.7.0.19718](https://wapt.tranquil.it/wapt/releases/wapt-2.7.0.19718-49874e91/), relue route par route dans ses sources : 248 opérations, dont 14 nouvelles, 2 retirées et 12 dont le droit demandé change. Chaque fiche dit à quelles versions elle s’applique, et **Version** limite la liste à votre serveur. Rien n’a été essayé sur un serveur 2.7. Recherchez un mot, une route, un droit ou un paramètre. Les fiches indiquent les références et les conditions connues. Les modules installés, les droits et les paramètres peuvent différer sur votre serveur. Voir aussi la [documentation API WAPT 2.6](https://www.wapt.fr/fr/doc-2.6/wapt-api.html). Ce répertoire ne lance aucun appel. Certaines opérations GET changent l’état du serveur.

## Comprendre un refus du serveur

1. Dans **Analyse du parc → Requêtes serveur → Répertoire**, choisissez la version du serveur. Le répertoire se consulte hors connexion et ne lance aucune opération.
2. Filtrez par **Droit exigé**, puis par **Mes droits → Droit manquant**. Comparez les conditions et le droit indiqué pour la version utilisée. Une opération absente de cette version ne devient pas disponible en changeant de compte.
3. Si un droit a changé depuis la connexion, utilisez [Relire mes droits déclarés](CONFIGURATION.md#contrôler-le-serveur-wapt). Contrôlez la date avant de recommencer la comparaison.

**À vérifier** peut signaler une condition particulière, un droit non identifié dans les sources ou une version inconnue. Un droit déclaré peut ne couvrir qu’une partie du parc. Seul le serveur décide lors de la demande.

## Créer une requête

1. **Créer une requête** reprend le résultat courant. Vous pouvez aussi utiliser le parc déjà chargé. Pour un autre jeu, exécutez d’abord la lecture voulue, par exemple un rapport autorisé.
2. Choisissez **Tous les critères** ou **Au moins un critère**. Ajoutez jusqu’à douze lignes. Exemple sur le parc fictif, État égal à ERROR et Site métier égal à AB. Choisissez Poste comme colonne de tri.
3. **Appliquer au tableau** recalcule les résultats et le graphique sur toutes les pages. La recherche rapide affine ce résultat. **Afficher dans Postes** exige un rapprochement fiable. Les correspondances ambiguës restent exclues.
4. **Mémoriser** conserve le modèle dans cette session. Rouvrez-le sur la même source avec le même paramètre et les mêmes colonnes. Relisez puis appliquez. La limite est de trente modèles. Les critères locaux ne sont pas enregistrés dans le widget épinglé.
5. Pour les sources Inventaire, Déploiement et Par poste, **Préparer le rapport SQL** propose un SELECT PostgreSQL si toutes les colonnes utilisées ont une correspondance vérifiée. Le SQL utilise les tables du modèle 2.6.1. Un champ calculé localement ou une comparaison non transposable empêche la copie. Le modèle ne reprend pas la recherche rapide. Le périmètre et les règles de classement de la base doivent être revus dans un environnement autorisé. Aucun SQL arbitraire n’est transmis au serveur. L’enregistrement d’un rapport sur le serveur reste externe.
