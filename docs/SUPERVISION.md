# Supervision et présentations

Dans **Parc → Supervision**, préparez un tableau pour le suivi du parc et une présentation pour la réunion. Chaque tableau possède ses propres widgets et ses diapositives. Vous pouvez réutiliser la même composition à chaque actualisation.

Sur grand écran, les graphiques utilisent la largeur du panneau et grandissent en fonction de la hauteur de la fenêtre. La taille des diapositives reste indépendante.

Si un UUID manque ou se retrouve sur plusieurs fiches, le résumé affiche une seule alerte. Deux fiches ayant le même UUID comptent pour deux fiches concernées. Les détails individuels restent bloqués pour ces identités. L’avertissement accompagne le contexte des graphiques et des présentations.

Pour comparer deux dates, régler une alerte par site ou préparer une réunion, consultez [Suivre le parc et préparer une réunion](SUIVRE-ET-PRESENTER.md).

## Préparer un bilan

1. Ouvrez **Parc → Supervision** et cliquez sur **Charger le parc** si nécessaire. Vérifiez la date du relevé et le nombre de postes accessibles.
2. Dépliez **Filtres**. Pour le bilan d’un seul site, sélectionnez-le dans **Site métier**. Les filtres sont communs avec le [Tableau de bord](TABLEAU-DE-BORD.md). Le compteur et les widgets tiennent compte de toutes les pages du résultat.
3. Cliquez sur **Nouveau tableau**, donnez-lui un titre, choisissez le modèle **Maintenance** puis **Créer**. Comparez les indicateurs **En erreur**, **À mettre à jour** et **Audits en erreur**. Une même fiche peut relever de plusieurs indicateurs.
4. Cliquez sur un chiffre clé, une catégorie active ou la flèche **Ouvrir dans Postes** pour vérifier les fiches concernées. L’ouverture du groupe ne coche aucun poste. Revenez dans **Supervision** et cliquez sur **Présenter** pour préparer les diapositives.

**Pour essayer sans connexion**, choisissez **Essayer la démonstration** avant de charger le parc. Les 2 844 postes sont fictifs. Vous pouvez composer un tableau, présenter les pages et exporter un exemple. Les épingles du compte et les liens vers les postes sont indisponibles. **Quitter la démo** ou changer de vue efface les modifications de cet essai. Les fichiers d’exemple que vous avez explicitement exportés restent sur le disque.

## Examiner un widget

Dans un tableau chargé depuis le parc, cliquez sur le nombre de **seuils atteints** pour rejoindre le premier indicateur en alerte. Chaque clic passe au suivant. La loupe **Agrandir** ouvre le détail hors du mode de personnalisation. Vous pouvez aussi atteindre la loupe avec Tab puis appuyer sur Entrée.

- Vérifiez la source, la date et le périmètre indiqués au-dessus du graphique. Un tiret remplace le chiffre quand WAPT n’a fourni la donnée sur aucune fiche. Zéro signifie qu’au moins une fiche fournit cette donnée. Pour les audits, zéro signifie seulement qu’aucun n’est signalé en erreur, y compris sur un parc sans audit. Un groupe coché avant la dernière actualisation demande d’être coché à nouveau. Les petites proportions positives arrondies à zéro s’affichent sous la forme « < 0,1 % ».
- Cherchez une valeur sous le graphique. La recherche ignore les accents et ne modifie ni le graphique ni les filtres du parc. Les résultats s’affichent par pages de 30, y compris les catégories regroupées sous « Autres » dans le graphique.
- Une flèche signale une ligne reliée à des postes. Cliquez dessus pour ouvrir ce groupe dans **Postes**. **Alt + ←** revient à **Supervision**. Pour fermer simplement le détail, appuyez sur **Échap**.
- Une série chronologique, une mesure de rapport ou un décompte de rapport tronqué ne se prête pas à un anneau. La vue affiche alors des barres et indique la raison. Le réglage du widget reste enregistré.

Sur les indicateurs chiffrés, la petite jauge représente la part du périmètre concernée. Pour le total filtré, elle compare le résultat au parc complet. Dans une légende, les flèches ou le survol mettent en évidence la catégorie et son repère sur l’anneau ou la courbe. Début et Fin rejoignent les extrémités de la légende. La consultation ne modifie pas les données de la présentation.

Les graphiques s’animent à l’ouverture. La réduction des animations dans Windows est respectée. Les filtres du tableau de bord ne rejouent pas l’animation des indicateurs à chaque frappe.

## Personnaliser un tableau

La liste en haut de la vue permet de passer d’un tableau à l’autre. Si le profil refuse l’écriture, le tableau choisi s’affiche quand même et le reste pendant la session, y compris après une actualisation. Vous pouvez créer **8 tableaux** de **40 widgets** chacun. Les modèles proposés sont **Vue d’ensemble**, **Implantation**, **Maintenance**, **Renouvellement et support**, **Équipement**, **Sécurité**, **Unités d’organisation**, **Direction** et **Tableau vide**.

1. Cliquez sur **Personnaliser → Ajouter un widget**. Choisissez l’**Indicateur** avant de modifier son titre. Renseignez la **Section** qui regroupera les widgets sur le tableau et dans la composition automatique.
2. Choisissez la **Représentation** parmi **Chiffre clé**, **Barres**, **Anneau**, **Colonnes**, **Courbe** et **Tableau**. La **Largeur** occupe un quart, la moitié ou toute la ligne. Vérifiez l’aperçu.
3. Réglez **Périmètre du widget** pour affiner le filtre commun. Choisissez de 1 à 20 **Catégories visibles**. Choisissez le **Type de seuil** parmi un nombre, une part de l’effectif, une hausse en nombre ou une hausse en pourcentage. **Seuil calculé pour** applique la règle à tout le widget, à chaque site métier ou à chaque service. Pour signaler la première erreur, choisissez **En erreur**, puis **Un nombre**, et saisissez 1 dans **Alerte à partir de**. Ce seuil accepte un entier de 0 à 10 000 000. Vérifiez la formule et les premiers résultats. Laissez le champ vide pour désactiver le signal. Ce réglage ne déclenche aucune action distante.
4. Cliquez sur **Enregistrer**. Déplacez les widgets avec les flèches ou par glissement. Un déplacement vers une autre section adopte la section d’arrivée. Cliquez sur **Terminer** pour retrouver les liens vers les postes.

**Dupliquer** reprend le tableau et sa présentation. **Retirer** depuis le tableau enlève également les placements du widget dans les diapositives. **Supprimer** retire le tableau avec sa présentation après confirmation. Le dernier tableau reste disponible. Utilisez **Annuler** ou **Rétablir** avant d’actualiser le relevé pour reprendre une modification récente.

## Choisir les sources et actualiser les chiffres

Les noms des rapports sont chargés après connexion. Dans **Ajouter un widget**, les rapports épinglés apparaissent dans **Indicateur** avec leur numéro, leur nom disponible et, le cas échéant, le titre personnalisé. Pour ajouter une nouvelle source, terminez vos modifications en cours puis choisissez **Épingler depuis le tableau de bord**. Ce bouton quitte le formulaire sans l’enregistrer. Dans le catalogue, cherchez le rapport puis cliquez sur **Ajouter**. Revenez dans Supervision pour choisir cette épingle.

**Rapports du serveur** actualise les noms. Cette lecture ne modifie ni les données des graphiques ni leurs titres personnalisés. Pour les résultats, utilisez les commandes ci-dessous.

| Source | Périmètre et mise à jour |
| --- | --- |
| Indicateurs du parc | Le calcul part des fiches retenues dans **Tableau de bord**. Le [bouton ⓘ](TABLEAU-DE-BORD.md#doù-vient-ce-chiffre-) donne la définition de chaque mesure. Chaque widget peut ensuite appliquer son propre filtre. **Contact ancien** reprend le nombre de jours réglé dans le tableau de bord. |
| Évolution de la session | Deux chargements du parc entier sont nécessaires. Retirez tous les filtres, même si toutes les fiches du dernier relevé correspondent. La déconnexion efface l’historique de la session. |
| Épingle d’inventaire | Les lignes suivent le relevé WAPT et les filtres appliqués aux postes. |
| Autre épingle | Dans **Tableau de bord → Mes widgets**, cliquez sur **Actualiser** sur le rapport concerné. Ces données portent sur le relevé entier. Si un filtre est actif, la supervision le signale et masque le résultat global. |

Une épingle est un widget ajouté au tableau de bord depuis une requête ou un rapport. Dans **Indicateur**, les épingles du compte actif portent la mention **Épinglé**. Vérifiez leur date de lecture. **Postes distincts** compte les fiches reconnues une seule fois. **Lignes du rapport** peut inclure plusieurs lignes pour un poste. Sans correspondance fiable, le résultat ne permet pas de cibler des postes.

Le lien d’un graphique ouvre les postes reconnus parmi les lignes utilisées pour son calcul. Un clic sur une catégorie ouvre uniquement les fiches de cette catégorie. Par exemple, si un graphique regroupe les postes par jour du dernier contact, les lignes sans date exploitable sont écartées. Le centre d’un anneau issu d’une épingle indique le nombre de lignes exploitables, même si la légende ne montre que les premières catégories.

**Actualiser le parc** relance la lecture de l’inventaire. Dans **Filtres → Actualisation**, choisissez la lecture manuelle ou un intervalle de 5, 15, 30 ou 60 minutes. L’actualisation automatique attend que la console soit disponible et les fenêtres de dialogue fermées. Un nouveau relevé vide la sélection et ferme les travaux en cours. La lecture est donc reportée tant que des postes ou un groupe sont cochés, qu’une campagne, un envoi, un tableau ou des autorisations sont en cours, qu’une saisie n’est pas envoyée ou qu’un aperçu attend votre décision. Le pied de page en donne la raison. Terminez ou annulez ce travail pour laisser passer la lecture suivante, ou cliquez sur **Actualiser le parc**.

L’éditeur reprend les chiffres disponibles à l’ouverture. **Couverture** et **Points à suivre** suivent le relevé à chaque réouverture tant que vous ne les modifiez pas. Une page modifiée conserve sa date. Le contrôle signale un changement de relevé. Dans **Source et limites**, vérifiez le périmètre et les réserves du relevé. La projection et l’export ne relisent pas automatiquement le parc. La projection reste possible si le profil refuse l’enregistrement. L’éditeur garde alors **Modifications à enregistrer**. Sur une diapositive exportée, un tableau ou un graphique qui n’affiche pas toutes les lignes l’indique, par exemple « Aperçu de 8 lignes sur 12 ». Pour actualiser un bilan, enregistrez la composition, revenez à la supervision, actualisez le parc et les rapports utiles, puis rouvrez la présentation.

## Mesures de l’annuaire et sondes

1. Dans **Annuaire → Explorateur AD → Espace local → Filtres LDAP**, enregistrez une expression autorisée. Ouvrez **Supervision AD**, choisissez le modèle, le périmètre, le type d’objet et la mesure. Définissez un seuil et une durée de validité, puis vérifiez l’aperçu.
2. Après confirmation, cliquez sur **Actualiser** pour lire l’annuaire. Une durée de validité dépassée indique qu’il faut relancer la lecture. Elle ne programme aucune requête.
3. Pour une mesure sur les données déjà disponibles, ouvrez **Sondes**. Choisissez un indicateur de l’inventaire WAPT chargé ou d’une copie AD. Vérifiez le périmètre avant le relevé. Ces sondes n’exécutent aucun script distant.
4. Dans **Parc → Supervision**, ajoutez un widget et choisissez une entrée **AD** ou **Sonde**. La console reprend les dernières mesures locales dès le chargement du parc. Elle signale les mesures expirées. Le périmètre dépend de la source choisie lors de la création. Les filtres appliqués aux postes ne recalculent pas la lecture AD.
5. Pour une courbe, effectuez au moins deux relevés. Pour un bilan mixte, organisez les diapositives et contrôlez les légendes avant l’export. Les titres, les libellés de catégories, les sites et les petits effectifs peuvent être confidentiels.

**Relire les widgets AD expirés** relance les lectures nécessaires, dans la limite du lot défini dans Entretien. **Recalculer les sondes** utilise les données déjà disponibles. L’option **AD · 5 min**, désactivée au départ, déclenche un contrôle des expirations toutes les cinq minutes. Elle attend si la fenêtre est masquée, si un dialogue est ouvert ou si une opération est en cours. Elle s’arrête à la sortie de Supervision, au changement de compte ou si la fonction est désactivée. La fraîcheur reste propre à chaque mesure.

Dans **Espace local → Entretien**, réglez séparément les plages UTC et le nombre de lectures par lot des campagnes, des widgets expirés et des sondes expirées. Le profil fixe les valeurs proposées à la création. Il ne modifie pas la validité des indicateurs existants.

Le profil conserve jusqu’à 20 widgets AD et 20 sondes. L’historique retient respectivement 24 et 30 mesures par indicateur. Réglez la validité entre 5 minutes et 7 jours. Le fichier portable peut conserver la composition des tableaux. Les lectures, filtres LDAP et copies privées restent dans l’espace Windows du compte concerné. Sur un autre profil, les mesures locales devront être recréées et associées au tableau.

## Composer les diapositives

À la première ouverture, les widgets sont répartis par section sur des pages au format 16:9. **Composer automatiquement** recompose les pages de widgets et conserve les pages qui contiennent uniquement des textes ou des cartes. **Répartir les widgets** réorganise seulement la page courante. **Annuler** et **Rétablir** permettent de reprendre les dernières modifications.

1. Dans **Diapos**, sélectionnez une miniature. **Ajouter une diapo** insère une page après celle-ci. Renseignez son titre au-dessus de la page. Les commandes de déplacement, de duplication et de suppression agissent sur la page sélectionnée.
2. Dans **Widgets du tableau**, recherchez un titre ou une section. Cliquez sur un widget ou faites-le glisser sur la page. Vous pouvez réutiliser le même widget sur plusieurs pages. Sur une page où il figure déjà, un clic le sélectionne.
3. Déplacez le widget à la souris. Les huit poignées règlent sa taille. Maintenez **Alt** pendant le déplacement pour suspendre la **Grille magnétique** ou décochez cette option.
4. Pour une position précise, réglez **Gauche**, **Haut**, **Largeur** et **Hauteur** en pourcentage de la zone utile. Les flèches déplacent le widget de 0,1 %. **Ctrl + flèche** modifie sa taille. Ajoutez **Maj** pour un pas de 1 %. La largeur et la hauteur minimales sont de 5 %.
5. **Premier plan** et **Arrière-plan** règlent les superpositions. **Retirer le widget** ou **Suppr** enlève uniquement le placement sélectionné. Le widget reste disponible dans le tableau.

Chaque présentation accepte **40 diapositives**, **20 widgets distincts par page** et **300 placements au total**. Le compteur au bas de l’éditeur indique les trois limites. Vous pouvez enregistrer une page vide pendant la préparation. Le contrôle propose de retirer les pages vides après confirmation. **Annuler** les rétablit. Si vous acceptez la réserve, le contrôle écarte les pages vides dès qu’il trouve une page remplie. Si toutes sont vides, il garde la première. Quand le contrôle est désactivé, remplissez ou retirez les pages vides avant de poursuivre.

## Enregistrer et projeter

**Enregistrer** ou **Ctrl + S** conserve les pages avec le tableau. **Retour à la supervision** propose d’enregistrer ou d’abandonner les modifications en attente. Si une autre fenêtre a modifié la composition, rechargez les tableaux avant de reprendre le travail.

**Présenter** tente d’enregistrer les modifications. Avant la projection ou l’export, le [panneau de contrôle](SUIVRE-ET-PRESENTER.md#composer-et-contrôler-les-diapositives) signale notamment un enregistrement en attente, les pages vides, les données manquantes ou expirées, les effectifs inférieurs à cinq et un relevé de plus de 24 heures. Cliquez sur une réserve pour voir sa page. Pour poursuivre en la signalant, cochez **Continuer malgré tout**, puis cliquez sur **Présenter malgré tout** ou **Exporter malgré tout**. Utilisez les flèches gauche et droite, **Précédent**, **Suivant** ou la liste des diapositives. Les touches **Début** et **Fin** atteignent la première et la dernière page. **Source et limites** reste accessible pendant la projection. **Revenir à la préparation** ou **Échap** ramène à l’éditeur.

La [configuration portable](CONFIGURATION.md#transférer-les-tableaux-et-les-présentations) conserve les compositions dans `WAPTEXT-Master.json`, à côté de l’exécutable. Les titres, sections, seuils, placements, textes et notes suivent le dossier. Les chiffres sont recalculés à partir du relevé accessible au compte connecté. Hors mode portable, les compositions sont séparées par compte WAPT et par serveur dans le profil Windows.

## Exporter le bilan

Consultez les [options de fichiers et la version anonyme](SUIVRE-ET-PRESENTER.md#exporter-une-présentation) pour exporter une seule page, préparer des graphiques modifiables ou masquer les petits effectifs.

Choisissez le format puis cliquez sur **Exporter**. Indiquez un nouveau nom de fichier et gardez l’extension proposée. Après relecture, **Fichier vérifié** indique le chemin et la taille. L’export utilise les pages en cours de préparation. Pour retrouver les changements à la prochaine ouverture, cliquez aussi sur **Enregistrer**.

| Format | Contenu |
| --- | --- |
| HTML | La présentation hors connexion contient des liens de navigation et une annexe **Données détaillées**. Pour obtenir le tableau seul, sans bouton ni lien, utilisez **Supervision → Plus → Exporter le tableau…**. |
| PDF | Pages 16:9 avec texte sélectionnable. L’encodage WinAnsi conserve les accents français. Les comparaisons de seuils utilisent `>=`, `<=` et `!=`. Les autres caractères non pris en charge peuvent apparaître sous la forme `?`. Utilisez le HTML si ces caractères sont nécessaires. |
| PPTX | Diapositives 16:9 avec textes et formes modifiables. Les valeurs correspondent au relevé utilisé pour l’export. |
| XLSX | La feuille **Présentation** rappelle le contexte et les pages. La feuille **Données** contient les indicateurs et les valeurs par catégorie. |
| CSV | Données en UTF-8 avec séparateur point-virgule et virgule décimale. Chaque ligne indique les diapositives concernées et le contexte du relevé. |

Seuls les widgets placés dans la présentation sont exportés. Dans les données détaillées, un widget répété sur plusieurs pages apparaît une seule fois, dans l’ordre de sa première apparition. Un emplacement étroit peut limiter le nombre de lignes visibles sur une diapositive. Agrandissez-le ou consultez les données détaillées. Si les informations de contexte sont longues, des pages **Contexte du relevé** complètent le PDF et le PPTX.

Dans le panneau de contrôle, **Relire** permet d’actualiser les mesures de l’annuaire proposées et indique le résultat de chacune. Pour les autres sources, revenez à la supervision pour les actualiser ou retirez les placements concernés. Une carte indisponible doit être retirée avant l’export. La préparation accepte jusqu’à 6 Mio de données et 100 000 lignes cumulées. Le moteur de génération limite les documents à 48 Mio. Si le bilan est trop volumineux, réduisez le périmètre ou répartissez les widgets entre plusieurs bilans.

**Gardez les bilans privés.** Les exports contiennent des chiffres et des libellés, y compris des catégories absentes de l’aperçu. Vérifiez le périmètre et les données détaillées avant toute diffusion. N’inscrivez aucun secret dans les titres, les sections, les textes et les notes. Les notes de l’orateur figurent dans les remarques du PowerPoint ordinaire.
