# Panier d’installation et vagues

Cette page détaille le déroulement d’une campagne et les reçus d’envoi. Pour choisir les postes, garder une campagne d’une session à l’autre, régler le passage entre les vagues ou revenir à une version, lisez d’abord [Déployer sans surprise](DEPLOYER.md).

## Préparer une campagne

1. Dans **Postes**, cochez les postes sur les pages voulues. Révélez les cases masquées par un filtre ou réduisez explicitement la sélection. Ouvrez **Lots et vagues**.
2. Choisissez le pilote de 0 à 50 postes, la taille des vagues de 1 à 1 000 postes, l’ordre et le filtre de disponibilité. La répartition peut équilibrer les sites, réserver une vague à chaque site, garder un seul poste par site ou suivre l’ordre du tableau. Elle se dessine pendant le réglage. Pour le premier essai, retenez un pilote et les postes joignables.
3. Cliquez sur **Ajouter des paquets**. Dans **Actions à distance**, vérifiez le client local et chargez le catalogue. Sélectionnez un paquet puis **Ajouter au panier**. Répétez pour les autres paquets et cliquez sur **Retour au panier**. Les flèches de navigation et le passage dans Postes conservent le même panier.
4. Utilisez **Monter**, **Descendre** ou **Retirer**. Le panier admet douze noms distincts et la simulation jusqu’à 120 000 couples poste et paquet. **Simuler la campagne** relit le catalogue sans lancer de demande. La simulation fige l’ordre des postes et des paquets. Fermez-la pour modifier les réglages.
5. Contrôlez les identités écartées, les postes hors ligne et le détail des vagues. Le nombre maximal de demandes correspond aux postes retenus multipliés par les paquets. Un paquet absent, plusieurs variantes, une version absente, un conflit direct dans le panier ou une dépendance introuvable au dépôt bloquent la préparation. Les champs non fournis restent à examiner. La compatibilité du poste et les délégations effectives demandent une vérification distincte.
6. **Relire les états WAPT** examine l’étape active, soit un seul paquet sur une vague. Le moteur vérifie l’UUID et les témoins de nom disponibles. Il exige un relevé individuel unique, un état d’installation OK et la version observée dans le catalogue pour compter un poste conforme. Toute version différente, ligne ambiguë ou opération en cours bloque la préparation. Une ligne absente avant le premier envoi laisse le poste candidat, sans prouver l’absence du logiciel.
7. Sur un banc autorisé uniquement, **Préparer cette étape** ouvre la vérification des cibles exactes dans **Actions à distance**. Relisez le paquet et le nombre de postes restant à traiter. Le dialogue de confirmation est lié à ce plan pendant trois minutes et ne peut servir qu’une fois. Le moteur relit le catalogue et les états lors de la préparation puis à la confirmation. Un écart de périmètre, de version ou de contenu observé impose une nouvelle vérification. La commande WAPT transmet le nom du paquet. Elle ne force aucune version.
8. Les envois sont séquentiels. Au premier échec ou doute, les demandes suivantes restent en attente. **Arrêter** empêche les transmissions restantes. Une demande acceptée par WAPT peut continuer après cet arrêt. Relisez les états avant de poursuivre. Une fois tous les postes de l’étape observés conformes, ou après votre décision selon la [règle de passage](DEPLOYER.md#passer-dune-vague-à-lautre), le curseur passe au paquet suivant de la même vague, puis à la première étape de la vague suivante. L’opérateur doit préparer et confirmer chaque envoi.

## Envoyer sans campagne

Dans **Actions à distance**, un envoi direct s’arrête lui aussi au premier échec ou doute. Le lot garde alors toute la sélection. Si vous préparez la même demande une seconde fois, le dialogue indique combien de postes l’ont déjà acceptée depuis l’ouverture de la console. **Garder les autres postes** les retire de la sélection. Vérifiez d’abord les échecs et les réponses à contrôler. Après un envoi incomplet ou une réinstallation non confirmée, le pied de page passe à l’orange.

### Un reçu pour chaque envoi direct

Avant chaque envoi depuis **Déploiement → Actions à distance**, WAPTEXT écrit un reçu dans votre profil Windows. Le reçu avance d’un poste juste avant chaque demande. Si la connexion tombe, si le PC s’éteint ou si le programme se ferme, WAPTEXT sait quels postes ont peut-être reçu la demande et lesquels n’ont rien reçu.

- Un même paquet ne repart pas sur un poste dont le résultat n’est pas confirmé. L’installation et le retrait d’un même paquet se bloquent l’un l’autre. Les autres postes et les autres paquets restent libres.
- Le refus arrive dès la préparation, avec les noms des postes concernés et deux boutons. **Relire les états** interroge WAPT. **Garder les autres postes** retire de la sélection ceux qui attendent une relecture.
- La carte **Envois à vérifier** montre chaque envoi en attente : demande, heure, nombre de postes, premiers noms, date de la dernière relecture.
- Après une fermeture brutale, un bandeau s’affiche une fois connecté : « Un envoi n’a pas de fin connue ». **Recharger et relire** relit le parc puis les états. **Plus tard** ferme le bandeau pour ce cas.

Rien ne repart tout seul. Aucune sélection n’est restaurée.

#### Quand un reçu disparaît

| Situation | Effet |
| --- | --- |
| Envoi refusé avant le premier poste, poste non atteint, arrêt demandé avant ce poste | Le poste est libre tout de suite. |
| Installation : état WAPT « OK » avec la dernière version du catalogue ou une date d’installation après l’envoi | Le poste est levé à la relecture. |
| Désinstallation : le paquet n’est plus dans la liste complète du serveur | Le poste est levé à la relecture. |
| Mise à jour du poste : état « OK » et dernier contact daté d’après l’envoi | Le poste est levé à la relecture. Un état sans date ne compte pas. |
| Audit ou actualisation acceptés par WAPT | Le reçu disparaît aussitôt. WAPT ne publie pas d’état à relire pour ces demandes. |
| Erreur, réponse perdue, poste absent du parc, liste incomplète | Le reçu reste. |

**Retirer le reçu** sert aux cas qui ne se régleront pas par une relecture. Le bouton s’active après une relecture ou au bout de sept jours. Une confirmation est toujours demandée. Retirer un reçu n’envoie rien et n’annule rien dans WAPT.

#### Limites

- Les reçus appartiennent au profil Windows et au couple serveur et compte WAPT. Un collègue sur un autre PC ne voit pas les vôtres. Ceux d’un autre compte sont ignorés. Ils sont seulement signalés quand ils dépassent sept jours.
- Le reçu ne contient ni nom de poste, ni UUID, ni serveur, ni compte en clair. Il garde le nom du paquet. L’ensemble est chiffré par Windows (DPAPI).
- Si le reçu ne peut pas s’écrire, l’envoi est refusé avant le premier poste. S’il ne peut plus avancer pendant un envoi, l’envoi s’arrête avant le poste suivant.
- Des reçus illisibles bloquent les envois directs jusqu’à leur retrait à la main dans Actions à distance.
- Les campagnes gardent leur propre reçu, sans changement.

## Suivre l’installation

Depuis une étape ou une ligne de résultat, ouvrez [File et journaux](SUIVI-REQUETES.md). Le sélecteur conserve les identités de la vague. Un changement de poste ne modifie aucune case du lot. La fermeture de la simulation libère le panier et conserve les reçus non résolus. L’installation directe refuse un paquet du panier actif et contrôle les reçus du couple poste et paquet à la préparation et à la confirmation.

## Reprendre après une interruption

- Si la session est ouverte, **Relire les états WAPT** conserve les demandes acceptées, en échec ou inconnues tant que le serveur ne montre pas la conformité. Une erreur d’installation relevée après l’envoi fait passer la demande acceptée à **Échec**, sans lever le blocage. Un poste refusé avant tout envoi, par exemple parce que sa fiche a changé, reste **différé**. **Préparer les différés** propose uniquement les postes sans émission, après résolution des autres cas. Si la fiche d’un poste reste refusée, retirez ce poste du lot. Le lien **Débloquer** ouvre l’assistant individuel pour les cas à examiner.
- Une campagne gardée avec **Garder pour plus tard** se [reprend à la session suivante](DEPLOYER.md#garder-une-campagne-et-la-reprendre), avec le même profil Windows, le même serveur et le même compte WAPT. Sans cela, reconstruisez le panier et la sélection après un changement de révision, de profil, une déconnexion ou une fermeture. Simulez puis relisez les états. Un marqueur antérieur sans preuve de conformité fait apparaître une issue inconnue et bloque cet envoi. Vérifiez le dernier inventaire, la file et le journal WAPT. Ne contournez pas un doute par une installation manuelle.
- La simulation expire après huit heures. Sans campagne gardée, le plan complet et les résultats détaillés restent en mémoire et seuls les marqueurs préalables aux envois du panier persistent. Ils couvrent au maximum 1 600 demandes non résolues par profil Windows, toutes sessions confondues. Chaque entrée contient une empreinte du serveur, du compte, de l’UUID et du paquet, avec un horodatage. Elle est protégée par DPAPI utilisateur dans la valeur HKCU `CampaignReceipts` et exclue des préférences portables. La protection reste liée au compte Windows après fermeture de session.
- Une relecture positive ou un non-envoi certain retire le marqueur. Les entrées expirées sont purgées au prochain accès après sept jours. Cette expiration ne prouve aucun résultat. Une interruption brutale peut laisser une étape entière à vérifier, y compris les postes encore en attente. Un journal inaccessible ou saturé empêche une nouvelle réservation. Les marqueurs concernent exclusivement le panier sur ce profil Windows. Ils ne coordonnent pas plusieurs techniciens et ne remplacent pas le journal du serveur.
- L’observation conforme établit l’état du paquet dans le relevé WAPT. Elle ne date pas l’exécution sur le poste et ne permet pas de l’attribuer à la campagne.

## Recette reproductible

Dans Rust, après reconstruction des composants indiqués dans RECONSTRUCTION.txt, exécutez les tests suivants.

~~~text
cargo test --locked --lib admin::campaign
cargo test --locked --lib admin::receipts
cargo test --locked --lib deploy::tests
cargo test --locked --lib waves::tests
cargo test --locked --lib native::tests::protected_campaign_roundtrip_without_registry
node ../Tests/test-campagne.js
node ../Tests/test-lots.js
node ../Tests/test-pilotage.js
~~~

Le test DPAPI est réservé à Windows et ne modifie pas le registre. Les tests de campagne simulent les réponses et le stockage. Ils ne valident ni la délégation réelle, ni le contrat exact d’un serveur, ni l’installation d’un paquet. Sur un poste isolé de recette, vérifier le schéma renvoyé par les lectures existantes du catalogue et des installations avant tout essai d’envoi. Contrôler séparément la persistance entre deux sessions, l’échec d’accès au registre et l’arrêt brutal après confirmation.
