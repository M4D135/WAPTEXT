# Suivre le parc et préparer une réunion

Dans **Parc → Supervision**, commencez par **Depuis hier** pour repérer les changements, puis ouvrez **Sites** pour retrouver les postes concernés. Pour préparer le bilan hebdomadaire, ouvrez **Réunion**. Les vues de suivi portent sur tout le parc accessible au compte. Le **Tableau** conserve les filtres du [tableau de bord](TABLEAU-DE-BORD.md).

Pour essayer sans serveur, choisissez **Essayer la démonstration**, puis **Présenter**. Insérez une couverture et ajoutez **Points à suivre**. Choisissez **Options → Version anonyme** puis **Exporter** pour examiner l’aperçu. Les données sont fictives. La carte, les versions enregistrées et les correspondances anonymes sont indisponibles en démonstration.

## Choisir ce qui reste sur le PC

Ouvrez **Configuration → Réglages et transferts → Données locales de ce profil**. Les deux durées se règlent séparément.

| Pour retrouver… | Ce qu’il faut garder | Durée au choix |
| --- | --- | --- |
| Les fiches qui ont changé dans **Depuis hier** | Un [relevé complet](CONSOLE.md) d’un jour précédent | Aucune, 1, 7 ou 30 jours |
| Les effectifs et les écarts dans **Tendances** | Un résumé par jour, pour le parc et chaque site | Aucune, 30, 90 ou 365 jours |

**Tendances → Garder 90 jours** active la seconde option. Le dernier relevé complet de la journée remplace le précédent. Un relevé partiel ou périmé ne crée aucun résumé. Le résumé contient des nombres ainsi que les noms et codes des sites. Les noms de postes, les noms de personnes et les adresses en sont exclus. Ces données sont chiffrées dans le profil Windows, par serveur et par compte.

Réduire la durée retire les jours trop anciens et leurs repères. **Ne rien garder** pour les résumés retire aussi leurs notes et repères. Avant d’effacer toutes les données du PC, vérifiez les comptes concernés.

## Depuis hier

1. Vérifiez les deux dates. Sans relevé complet antérieur conservé, ouvrez les réglages proposés et prévoyez une première comparaison un autre jour.
2. Repérez les postes passés en erreur, en échec d’audit ou hors ligne, ceux revenus après une longue absence et ceux sortis d’erreur. **Ouvrir** donne la liste concernée dans **Postes**, sans rien cocher.
3. Examinez **Hors du relevé actuel** sur place. Un déplacement ou une restriction de droits peut expliquer une disparition. De même, un poste apparu pouvait déjà exister.
4. Pour lire **Comptes verrouillés**, ajoutez la mesure **Utilisateurs verrouillés** dans **Supervision AD**. Sans cette mesure, la ligne affiche « – ».

Après une actualisation, **Par où commencer** classe les groupes à examiner par gravité puis par effectif. Un clic ouvre leurs fiches.

## Tendances et comparaisons

Dans **Tendances**, choisissez une mesure et un site. Survolez un point ou sélectionnez-le au clavier pour lire sa date et sa valeur. **Note…** permet d’indiquer un événement du jour en 120 caractères. Évitez les noms et les renseignements confidentiels.

Placez les repères **A** et **B** sur deux jours. Sans B, la comparaison utilise le relevé affiché. Les repères ne contiennent que des chiffres. Pour remonter aux fiches, utilisez **Depuis hier**.

Sous un chiffre clé, l’écart se lit avec ses deux dates. La référence est le relevé précédent de la session ou, à défaut, le dernier résumé gardé. Si la console affiche « – », lisez la raison indiquée. Un filtre, une donnée absente, un relevé incomplet ou périmé ou une variation d’effectif supérieure à 20 % peuvent empêcher le calcul.

Dans **Comparer**, choisissez deux dates, deux sites, deux tableaux sur le même relevé ou deux rapports épinglés déjà lus. Vérifiez les dates et les périmètres des rapports. Pour les sites, passer de 10 % à 15 % représente un écart de 5 points.

## Repérer les sites à examiner

Dans **Sites**, choisissez les indicateurs. Chaque case donne le nombre de postes concernés et l’effectif pour lequel la donnée est connue. Une case hachurée avec « – » indique une donnée inconnue. Cliquez sur une case pour examiner le groupe dans **Postes**.

**Cinq sites qui se dégradent** classe les plus fortes hausses d’erreurs. **Voir sur la carte** ouvre la couche **Dégradation** de [Sites et carte](CARTE.md). Une variation d’effectif supérieure à 20 % empêche la comparaison.

Dans le panneau du site, la **Cause dominante** doit concerner au moins deux postes et un tiers des postes à traiter. Pour voir les paquets en cause, demandez le **Relevé étendu**. Consultez d’abord les fiches du motif. **Lot signal seul** remplace la sélection. **Lot sur ces sites…** donne un aperçu par site avant **Préparer ce lot**. La préparation ne lance aucune intervention.

## Créer un indicateur

**Nouveau tableau** propose notamment **Sécurité**, **Unités d’organisation** et **Direction**. Pour le modèle Sécurité, créez et lisez les mesures correspondantes dans [Supervision AD](SUPERVISION.md#mesures-de-lannuaire-et-sondes). Les mesures manquantes apparaissent avec un tiret.

1. Cliquez sur **Nouvelle règle**. Pour repérer les postes en erreur qui répondent encore, combinez l’état WAPT et la connexion. Vous pouvez imposer jusqu’à cinq conditions simultanées.
2. Lisez la règle et ses trois effectifs. Un poste est inconnu si une donnée manque et qu’aucune autre condition ne l’exclut. Corrigez les conditions incompatibles signalées.
3. Choisissez un chiffre clé ou une répartition puis **Créer**. L’indicateur rejoint **Mes règles**. Un clic ouvre les postes retenus sans les cocher. Pour changer la règle, utilisez **Personnaliser → Modifier → Modifier les conditions**.

**Dupliquer avec variante** crée une copie du widget dans la même section et vous laisse modifier son périmètre. Pendant la personnalisation, effacez recherche et tri pour déplacer un widget. **Note** ajoute jusqu’à 160 caractères visibles sur le tableau. Cette note reste hors des impressions, des présentations et des exports.

**Ctrl + 1** à **Ctrl + 8** change de tableau. **Alt + A** atteint le prochain widget en alerte.

## Vérifier la conformité

Dans **Personnaliser → Ajouter un widget**, choisissez un indicateur de conformité. Une répartition montre aussi les cas inconnus. Ouvrez-les à part pour comprendre ce qui manque.

| Indicateur | Lecture à faire |
| --- | --- |
| Paquet attendu | Donnez le nom exact, puis cliquez sur **Lire ce paquet**. Une version saisie fixe le minimum, sauf si vous cochez **Exactement cette version**. |
| Paquets en erreur | Utilisez **Lire le relevé étendu**. Le résultat dépend des données remontées par l’agent. |
| Dernier bilan Windows | Lancez **Tableau de bord → Bilan Windows** dans la même fenêtre. |
| Qualité du relevé, écarts de site, inventaires anciens, utilisateurs observés | Le relevé affiché suffit. Le dernier indicateur compte les postes sans afficher les noms des utilisateurs. |

Après une actualisation du parc, relisez le paquet et le relevé étendu. Une lecture incomplète ne permet pas de conclure à l’absence d’un paquet. Un identifiant de poste absent ou partagé rend lui aussi le résultat inconnu.

Dans **Analyse du parc → Parc chargé → Paquets en erreur**, une deuxième lecture du relevé étendu distingue les nouvelles erreurs, les corrections et les cas impossibles à comparer. **Requêtes serveur** donne accès aux rapports. Dans **Logiciels et correctifs → Correctifs**, vous pouvez [copier jusqu’à vingt références](CONNAITRE-LE-PARC.md) sans lancer d’installation.

## Régler les seuils

Dans **Personnaliser → Modifier**, choisissez le **Type de seuil** et saisissez la valeur dans **Alerte à partir de**. Par exemple, pour suivre les erreurs par site, choisissez une part de 5 % et réglez **Seuil calculé pour** sur chaque site métier. Vérifiez la formule et l’aperçu avant d’enregistrer.

Le seuil peut aussi porter sur un nombre, une hausse en nombre ou une hausse en pourcentage. Une hausse exige une référence comparable. Le calcul en pourcentage exige une valeur de départ différente de zéro. Le bandeau signale les nouveaux franchissements. **Journal** conserve les passages de la session avec les valeurs avant et après.

## Préparer la réunion

Dans **Réunion**, lancez les étapes une à une. Choisissez un tableau ou un modèle, chargez le parc, relisez les mesures expirées de l’annuaire, vérifiez les seuils, comparez avec la semaine précédente et préparez les pages. La comparaison cherche un résumé du même périmètre vieux de 5 à 9 jours.

**Réessayer** reprend l’étape en échec. **Passer cette étape** laisse une mention sur la page concernée. Cliquez sur **Ouvrir la présentation**. Un tableau issu d’un modèle peut resservir la semaine suivante. Les pages ajoutées pour la réunion restent temporaires.

## Composer et contrôler les diapositives

Dans le tableau, **Présenter** ouvre [l’éditeur](SUPERVISION.md#composer-les-diapositives). **Couverture** reprend le titre, la date, la source, le périmètre et l’effectif. **Points à suivre** rassemble les seuils atteints, les sources absentes, les mesures expirées et les petits effectifs. Tant que vous ne modifiez pas ces pages, elles suivent le relevé à la réouverture. Après modification, vérifiez leur date.

**Texte** ajoute une page libre. **Carte des sites** utilise les coordonnées des lieux de rattachement sur un fond hors ligne. Les **Notes de l’orateur** restent invisibles en projection. Elles apparaissent dans les remarques du fichier PowerPoint ordinaire.

1. Cliquez sur **Enregistrer** puis **Présenter** ou **Exporter**. Le panneau de contrôle s’ouvre si des réserves subsistent. Cliquez sur une ligne pour voir la page concernée.
2. Examinez les pages vides, les données manquantes ou expirées, les groupes de moins de cinq postes, un relevé de plus de 24 heures ou un enregistrement en attente. Retirez les pages vides après confirmation. **Annuler** les rétablit. La relecture des mesures AD expirées donne le résultat de chacune.
3. Si la réserve est acceptable, cochez **Continuer malgré tout** et confirmez la projection ou l’export. La première page signale la réserve. Remplissez au moins une page utile. Une même réserve déjà acceptée peut ne plus être proposée dans cet éditeur.
4. En projection, consultez la prochaine page indiquée, cliquez sur le pied pour lire la source et les limites ou sur le temps écoulé pour le remettre à zéro. **Échap** revient à l’éditeur.

Un brouillon non enregistré peut être repris à la réouverture sur le même relevé. Une nouvelle lecture du parc empêche sa reprise. La déconnexion et la fermeture l’effacent.

## Exporter une présentation

Dans **Options**, vous pouvez limiter le HTML, le PDF ou le PowerPoint à la page en cours, ajouter une feuille Excel par section ou rendre les graphiques PowerPoint en anneau et en barres modifiables.

**Version anonyme** remplace les sites par des lettres, masque les effectifs inférieurs à cinq et retire les noms reconnus, la carte, les notes, la source et le périmètre. Examinez l’aperçu avant l’enregistrement. Si un nom reconnu subsiste, l’export s’arrête. Relisez aussi les titres et les textes libres. Plusieurs chiffres recoupés peuvent permettre de reconnaître une personne ou un site.

Dans **Supervision → Plus → Correspondances anonymes**, les correspondances des dix derniers exports sont consultables sur ce PC. Protégez-les. Les réglages de conservation permettent d’effacer les versions des tableaux et les correspondances.

## Utiliser le menu Plus

| Commande | Usage |
| --- | --- |
| Écran mural | Faites défiler les tableaux choisis en plein écran, de 5 à 600 secondes chacun. Vérifiez l’âge du relevé. Le défilement ne le renouvelle pas. **Échap** revient à Supervision. |
| Exporter le tableau | Enregistrez un HTML hors connexion sans lien ni bouton, ou un CSV par widget et catégorie avec date, source et périmètre. Une valeur absente reste vide dans le CSV. |
| Capturer les chiffres | Relevez quatre valeurs au choix dans une ligne datée. Enregistrez le CSV avant la déconnexion pour garder ces lignes. |
| Versions du tableau | Comparez une des cinq dernières versions enregistrées sur ce PC, puis confirmez le tableau et la date. La restauration est refusée si un indicateur nécessaire a disparu. |

## Compatibilité et réglages

**Un tableau qui contient un texte, une carte, des notes ou un nouveau widget passe en version 2.** Une règle composée, un seuil avancé ou une note de widget peuvent aussi imposer ce format. Une ancienne version de WAPTEXT le conserve sans l’ouvrir. Avant de transférer une [configuration portable](CONFIGURATION.md#transférer-les-tableaux-et-les-présentations), vérifiez les titres, les textes et les notes qu’elle contient.

Dans **Configuration → Réglages et transferts → Fonctionnalités**, la rubrique **Analyse** regroupe les vues de suivi, les seuils et les indicateurs. La rubrique **Parc** permet de régler entre autres les pages, le contrôle, les exports et l’écran mural.
