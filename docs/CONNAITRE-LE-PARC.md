# Connaître le parc

Savoir ce qui est installé, ce qui vieillit et ce qui ne concorde pas, puis ouvrir les postes concernés. Tout se lit : rien de ce guide n’installe, ne retire ni ne coche quoi que ce soit.

Une donnée absente s’affiche « – » ou « Inconnu ». Elle n’est jamais comptée comme bonne, ni comme mauvaise. Chaque nombre donne sa source et sa date, et ouvre la même liste dans **Postes**.

| Je veux… | Où cliquer |
| --- | --- |
| Mémoire, disque, dernier démarrage et version exacte de Windows | Postes → **Relevé étendu** |
| Les postes à renouveler ou à redémarrer | **Analyse du parc**, ou les raccourcis de Postes |
| Les agents WAPT en retard | Analyse du parc → Agents WAPT |
| Les versions de Windows bientôt sans support | Analyse du parc → Fin de support |
| Les sites où des postes ne répondent plus | Analyse du parc → Silencieux par site |
| Un logiciel et ses versions dans tout le parc | Analyse du parc → Logiciels et correctifs |
| Les postes à qui il manque un correctif | Même onglet, **Correctifs Windows** |
| Une machine enregistrée deux fois | **Qualité du parc** |
| Les écarts entre WAPT et l’annuaire | Annuaire → Explorateur AD → **Écarts WAPT / annuaire** |
| Comparer un poste à ceux de son site | Clic droit → **Comparer à son site…** |
| Réunir le dossier d’un poste qui sort du parc | Clic droit → **Préparer un retrait…** |
| Noter une garantie | À traiter → **Garanties** |

## Le relevé étendu

Le chargement habituel reste court : il ne lit ni la mémoire, ni les disques, ni la date de démarrage. Le bouton **Relevé étendu** les ajoute pour tout le parc chargé, en une seule lecture du serveur WAPT. Il se trouve dans **Postes**, dans **Inventaire** et en haut d’**Analyse du parc**.

- Rien ne part sans un clic. Aucun poste n’est contacté. La lecture s’arrête comme les autres et ne bloque pas l’écran.
- À côté du bouton, la date de la lecture et le nombre de postes mesurés. Si une relecture échoue, les mesures précédentes restent, avec leur date et la raison de l’échec.
- Une recherche qui a besoin de ces mesures le dit et propose la lecture. Elle ne vide pas la liste en silence.
- Un champ que le poste n’a pas transmis s’affiche « – ». Il n’est jamais compté comme faible ou ancien. Une date d’usine, 1601 ou 1970, est traitée comme absente.
- Le serveur refuse les colonnes détaillées : la console relit les colonnes simples et l’écrit dans l’infobulle du bouton.
- Un nouveau relevé, un autre compte ou un autre serveur effacent ces mesures. Il faut relancer la lecture.
- Une fiche sans UUID, ou dont l’UUID est partagé, ne reçoit aucune mesure.

Neuf colonnes s’ajoutent dans **Postes → Colonnes**, masquées au départ : mémoire, disque libre, dernier démarrage, redémarrage Windows Update, version complète de Windows, fin de support, âge estimé, numéro de série, processeur. Deux jeux prêts, **Matériel** et **Windows**, les réunissent. Elles se trient et se filtrent comme les autres. Quand un filtre utilise une mesure dont la colonne est masquée, la colonne s’affiche le temps du filtre.

| À taper dans la recherche | Trouve |
| --- | --- |
| `memoire:<8go` | Moins de 8 Gio lus par Windows. Un poste vendu avec 8 Go en montre 7,8 : il sort aussi |
| `disque:<20go` | Moins de 20 Gio libres sur le disque de Windows |
| `demarrage:>30j` | Pas redémarré depuis plus de 30 jours |
| `support:[90j]` | Fin de support dans 31 à 90 jours |
| `redemarrage:[windowsupdate]` | Windows Update attend un redémarrage |
| `memoire:[absent]` | Postes sans cette mesure |

## Les listes prêtes

Les raccourcis de Postes, les cartes d’Analyse et les indicateurs de Supervision donnent le même nombre et ouvrent la même liste. Un clic ouvre les postes sans en cocher aucun. Pour agir, cochez dans Postes puis préparez votre lot comme d’habitude.

- **Agent en retard** : versions plus anciennes que la version de référence. C’est celle du paquet `waptupgrade` le plus récent si le dépôt a été lu, sinon celle du serveur. Elle s’affiche avec sa source et sa date. Sans version lisible, le nombre est « – » et rien n’est filtré. **Lire le dépôt** la donne. Le serveur donne parfois un numéro incomplet, « 2.6.1 » : l’écran prévient alors que tous les agents 2.6.1 sont dits à jour.
- **Fin de support** : dépassée, 30 jours au plus, 31 à 90, 91 à 180, inconnue. Les dates viennent d’une table fournie avec WAPTEXT, sans Internet. Une version absente de la table reste « inconnue ». Les mises à jour étendues payantes ne sont pas visibles dans WAPT.
- **Disque presque plein** : moins de 10 % ou de 10 Gio libres sur le disque de Windows.
- **Mémoire faible** : moins de 8 Gio installés. La petite part réservée au matériel n’est pas comptée comme un manque.
- **Matériel ancien** : cinq ans et plus, d’après la plus ancienne des dates du BIOS et de l’installation de Windows. Un BIOS mis à jour rajeunit le poste.
- **Dernier démarrage** : plus de 15, 30 ou 60 jours, au choix dans la pastille.
- **Redémarrage Windows Update** et **Redémarrage en attente** : donnés par l’agent WAPT 2.7. Un agent plus ancien ne les transmet pas, la colonne affiche « – ». Analyse donne leur nombre à la ligne « Attente de redémarrage inconnue ». Une mise à jour de composants Windows compte avec Windows Update.

## Analyse du parc

Cinq cartes : agents WAPT, fin de support, matériel, postes à redémarrer, silencieux par site. Chacune donne ses nombres, sa source et sa date. **Détail** ouvre un tableau à trier, à ouvrir ligne par ligne et à exporter en CSV. Si le parc se relit pendant ce temps, le tri et la position restent. On y arrive aussi par **Analyses** dans Postes et par Ctrl + K.

- **Matériel du parc** : répartition par modèle, âge estimé, mémoire ou place libre. Les postes sans mesure ont leur propre ligne. Quand personne n’a cette mesure, chaque tranche affiche « – », jamais 0. Le relevé WAPT ne donne pas l’état des batteries : la ligne reste à « – ».
- **Silencieux par site** : choisissez 7, 15, 30, 60 ou 90 jours. Chaque ligne donne l’effectif du site, les postes au-delà du seuil, les contacts inconnus et le plus ancien contact. Un clic ouvre ces postes de ce site.

## Un logiciel dans tout le parc

1. Tapez un mot d’au moins trois caractères, puis **Rechercher**.
2. Le tableau donne, par logiciel, le nombre de versions et de postes, la version la plus fréquente et la plus récente.
3. **Détail** montre chaque version. **Ouvrir dans Postes** affiche ses postes, sans en cocher aucun.
4. **Préparer un lot** ouvre les postes en retard sur la version la plus récente vue dans le parc. Si aucune version n’est lisible, le retard affiche « – » et le bouton est grisé.

Dans **Postes**, écrire `logiciel:archiveur` propose **Le chercher dans tout le parc**.

Si la réponse est coupée, un message le dit et le bouton « Sans ce logiciel » disparaît. Précisez alors le nom.

Dans la fiche d’un poste, onglet **Logiciels**, le bouton **Compter** de la colonne **Dans le parc** donne les mêmes nombres pour une ligne.

## Logiciels attendus et interdits

Une règle porte un nom, un logiciel, un type (attendu ou interdit), une version minimale facultative, des sites et des groupes WAPT. Quarante règles au plus. La liste est gardée avec vos réglages.

**Comparer au parc** lit chaque logiciel de la liste, puis montre les écarts : absent, présent, version trop ancienne, inconnu. Le tableau s’ouvre dans **Postes** et s’exporte.

- Le nom doit être celui de l’onglet **Logiciels**. **Ajouter à la liste…** le recopie. Si aucun logiciel ne porte exactement ce nom, l’écran le dit et donne les noms proches, ou demande de vérifier l’orthographe. Le widget signale aussi ce nom à vérifier.
- WAPT ne sépare pas les groupes des paquets affectés un par un au poste. La liste **Groupes WAPT** montre les deux.
- Une version illisible est « inconnue », pas « trop ancienne ».
- Les écarts restent affichés jusqu’à la fermeture. Ils ne sont pas relus tout seuls.

En **Supervision**, ajoutez le widget **Logiciels · Écarts à la liste**. Avant une comparaison, il demande de la lancer et n’affiche pas 0.

## Un correctif Windows dans tout le parc

Tapez un numéro (KB) ou des mots du titre. La console montre les postes par état.

Dans **Analyse du parc → Logiciels et correctifs → Correctifs**, cochez jusqu’à vingt correctifs, même en plusieurs recherches. **Copier les identifiants** reprend le numéro KB, l’identifiant WAPT et le titre. Cette sélection ne déclenche aucune installation. Une nouvelle lecture du parc efface la sélection.

| État | Sens |
| --- | --- |
| Installé, Manquant, En erreur, Écarté | Réponse de WAPT pour ce poste |
| Redémarrage attendu | Le poste doit redémarrer, pour ce correctif ou pour une autre raison. Il compte aussi dans son état. « – » : WAPT ne le dit pas |
| Non cité | Le relevé du poste ne parle pas de ce correctif. Cela ne prouve pas un manque |
| Inconnu | Aucun relevé Windows Update reçu, ou identité à vérifier |

Un correctif sans numéro KB, comme un pilote, ne se cherche pas ici. L’écran indique combien WAPT en connaît.

Un refus (403) veut dire que WAPT Windows Update est arrêté sur le serveur, ou que le compte ou la licence ne le permet pas. WAPT ne précise pas lequel.

## Valeurs d’audit

1. Cochez des postes dans **Postes**, puis **Valeurs d’audit** dans la barre de sélection.
2. Choisissez une liste de valeurs et lancez la lecture. Les postes sont lus par vingt, mille au plus.

Le tableau donne le poste, la clé, la valeur et la date du relevé. **Filtrer** garde les lignes d’une clé ou d’une valeur, par exemple « uefi – ». **Ouvrir dans Postes** ouvre alors ces postes seulement. « – » : valeur absente ou non reconnue. Après un arrêt, les lots déjà lus restent et le nombre de postes non lus est affiché.

Aucune clé confirmée ne donne encore l’état du démarrage sécurisé ni celui des certificats de 2011. La console propose les repères de l’inventaire (UEFI, BIOS, modèle) et **Clés présentes**, qui liste les clés reçues sans leur valeur.

## Une même machine sous deux noms

**Qualité du parc** montre trois contrôles en plus :

| Contrôle | Ce qui rapproche deux postes | Donnée nécessaire |
| --- | --- | --- |
| Même numéro de série | Le numéro lu dans la machine | Le relevé étendu |
| Même adresse MAC | Une carte réseau physique | Le relevé habituel |
| Même adresse IP | La même adresse sur deux postes vus dans la même heure | Le relevé habituel |

Le clic ouvre la liste sous les contrôles. Chaque groupe donne les noms, les noms DNS, la connexion et le dernier contact. **Côte à côte** compare les fiches dans Postes, jusqu’à quatre. Au-delà, **Voir la liste** ouvre Postes sur le groupe. Rien n’est coché.

- Un numéro vide ou générique, une adresse absente ou celle d’une carte virtuelle ne créent jamais de doublon.
- « – » au lieu d’un nombre : la donnée n’a pas été lue. Ce n’est pas zéro.
- L’adresse suit le réglage d’affichage de Postes. Masquée dans Postes, elle l’est ici, même si les groupes étaient déjà ouverts.
- Comparaison des postes coupée dans les réglages : le bouton devient **Voir la liste**.

## Comparer le parc et l’annuaire

**Annuaire › Explorateur AD › Écarts WAPT / annuaire** compare le parc chargé avec les ordinateurs de l’annuaire. Rien n’est modifié.

Choisissez d’abord ce qui sert de référence :

- **Lire tous les ordinateurs** : tout le périmètre de la console ;
- **Lire l’unité…** : l’unité ouverte dans l’explorateur et ses sous-unités ;
- **Recherche courante** : le dernier résultat, s’il liste des ordinateurs ;
- **Copie du…** : une copie hors connexion.

La première ligne donne la date des deux lectures et le nombre de lignes de chaque côté. Une phrase signale tout ce qui manque à la lecture.

| Famille | Sens |
| --- | --- |
| Désactivés mais en service | Le compte est désactivé et le poste répond, ou a répondu depuis moins de sept jours |
| Noms DNS différents | Même nom court, suffixe différent |
| Systèmes différents | WAPT et l’annuaire n’annoncent pas le même Windows |
| Dans l’annuaire seulement | Un compte ordinateur sans fiche WAPT |
| Dans WAPT seulement | Une fiche WAPT sans compte là où il devrait être |
| Postes fantômes | Parmi les précédents, ceux sans contact depuis 30, 90 ou 180 jours |
| Hors de la branche lue | La lecture ne permet pas de conclure, ou l’agent situe le poste dans un autre domaine |
| Noms partagés | Plusieurs fiches portent ce nom : aucune n’est choisie |

Chaque ligne affiche les deux valeurs quand elles existent. « – » à la place d’un nombre veut dire que la lecture ne permet pas de répondre : la phrase sous les familles dit pourquoi.

- **Postes** ouvre le poste, **Ouvrir la liste dans Postes** ouvre toute la famille filtrée. Rien n’est coché.
- **Fiche AD** relit l’objet dans l’annuaire.
- **Chercher dans l’annuaire** reprend le nom du poste dans la recherche.
- **Exporter en CSV…** enregistre la liste affichée. Le bouton suit le réglage « Export CSV des tableaux ».

### Quand un poste est dit absent

Seulement après une lecture entière. Une recherche filtrée, une lecture limitée ou une copie partielle classe ces postes dans « Hors de la branche lue ». Une seule unité lue en entier prouve l’absence des postes que leur agent y situe, et d’eux seuls.

Un poste que l’agent situe dans un autre domaine n’est jamais dit absent. Si le relevé WAPT est partiel, la vue le dit : un ordinateur « dans l’annuaire seulement » peut alors manquer au relevé, pas à WAPT.

Un poste sans date de contact ne peut pas être classé fantôme. La vue en donne le nombre.

Un ordinateur que votre compte n’a pas le droit de lire paraît absent. Vérifiez avec un compte habilité avant de conclure.

### Corriger

Le bouton relit d’abord la fiche, puis s’arrête à la préparation. L’envoi garde sa confirmation habituelle.

| Écart | Bouton | Ce qui s’ouvre |
| --- | --- | --- |
| Compte désactivé, poste en service | Voir la réactivation | Le bouton de réactivation de la fiche, sans l’activer |
| Compte actif sans fiche WAPT | Préparer la désactivation | L’aperçu de la désactivation |
| Compte désactivé sans fiche WAPT | Étudier le retrait | Le diagnostic de retrait |

Si l’état a changé, si vos droits ne suffisent pas ou si la lecture seule est active, un message le dit et rien n’est préparé.

## Vérifier des postes cochés dans l’annuaire

Dans **Postes**, cochez les machines puis cliquez sur **Vérifier dans l’annuaire**, l’icône d’arborescence de la barre de sélection. La vue ne montre que ces postes, avec ceux qui ont bien leur compte. Jusqu’à 160 postes, seuls leurs comptes sont demandés. Au-delà, tous les ordinateurs sont lus.

Un nouveau relevé du parc rend cette vérification caduque : la vue demande de la relancer.

## Comparer des postes

| Depuis | Geste | Colonnes |
| --- | --- | --- |
| Postes | Cocher deux à quatre postes, **Comparer** | Ces postes |
| Un poste | **Comparer à son site…** | Le poste et la valeur la plus répandue de son site |
| Un poste à l’UUID partagé | **Comparer les fiches au même UUID…** | Ces fiches |

Choisissez **Identité**, **Matériel**, **Logiciels**, **Paquets** ou **Correctifs**. Une liste se lit au premier clic, pas avant. **Ajouter** complète la comparaison par un nom, **Retirer** enlève une colonne. Quatre colonnes au plus : si l’UUID figure sur plus de fiches, la fenêtre l’indique.

- « – » : la donnée n’existe pas sur ce poste. « Inconnu » : elle n’a pas pu être lue, ou la liste est partielle.
- Chaque colonne garde sa date. Un avertissement signale un modèle ou un système différent.
- Le nom, l’adresse, le compte et le numéro de série changent d’un poste à l’autre : ils s’affichent sans compter comme des différences. Entre deux fiches du même UUID, les données d’identité comptent.
- Pour les listes d’un site, **Lire 10 postes du site** lit les dix postes vus le plus récemment. Il faut au moins cinq listes entières. Une valeur n’est retenue que si plus de la moitié des postes la portent.
- **Copier les différences** ne reprend que les lignes différentes. Une donnée masquée dans Postes reste masquée.

La comparaison ne coche rien, ne change pas le poste choisi et n’envoie rien.

## Préparer un retrait

Sur un poste, **Intervenir** ou le clic droit, puis **Préparer un retrait…**. Le dossier réunit sur une seule fenêtre le dernier contact, l’inventaire, le modèle, le numéro de série, l’état WAPT, la file, le dernier utilisateur observé, l’objet de l’annuaire, la date LAPS, la garantie et votre note.

- L’inventaire du poste se lit à l’ouverture. L’annuaire se lit avec **Lire l’annuaire**.
- Chaque ligne a son lien vers l’écran où la vérifier.
- Le dernier contact et le dernier inventaire prennent la date la plus récente, entre le relevé du parc et la lecture du poste.
- La garantie se retrouve par le numéro de série. Avant la lecture de l’inventaire, elle se retrouve par l’UUID de la fiche, et la ligne le dit.
- Une donnée absente ou refusée affiche « Inconnu », avec la raison. Le haut de la fenêtre compte toutes ces lignes. L’orange signale ce qui montre que le poste sert encore.
- LAPS : la date seule. Le mot de passe n’est jamais demandé. « Inconnu » peut vouloir dire que votre compte n’a pas le droit de voir cette date.
- **Enregistrer le dossier…** crée un fichier CSV sur votre PC. Sa première ligne rappelle qu’il est privé.

Le dossier ne supprime rien et ne le propose pas. Un poste à l’UUID absent ou partagé doit d’abord être vérifié dans Postes.

## Matériel d’un poste

- **Disque système** : part libre, Gio libres et taille. Orange sous 10 % ou 10 Gio, rouge sous 3 % ou 2 Gio. Un clic montre les volumes dans les propriétés. Un poste sans C: affiche « Non mesuré ».
- **File WAPT** : en cours, à installer, à retirer, à mettre à jour, erreurs. Un seul compteur manquant et la ligne affiche « Non lue ».
- **Âge estimé** : d’après la date du BIOS, affichée à côté. Une mise à jour du BIOS rajeunit le poste.
- **Agent WAPT** : version, port, protocole et édition quand ils sont reconnus.
- **Copier la synthèse** montre le texte avant de le copier. Les numéros de série y sont remplacés par un tiret. Décochez la case pour les garder.
- L’onglet choisi, **Propriétés** ou **Synthèse**, reste le même d’un poste à l’autre.

## Garanties

**À traiter**, onglet **Garanties**, ou la carte **Garantie** d’un poste. Le registre se remplit à la main : date d’achat, fin de garantie, fournisseur, note courte. Il reste sur votre PC, pour votre compte WAPT. Rien n’est écrit dans WAPT et rien ne se déduit du modèle.

- Le numéro de série relie la garantie à la machine. L’UUID noté reste affiché : s’il a changé, la fiche le dit.
- **Aperçu** montre ce qui va changer, **Enregistrer** l’écrit.
- **Choisir un fichier CSV…** contrôle chaque ligne. Une seule ligne fausse et rien n’est enregistré. Les 200 premières lignes s’affichent, avec l’ancienne valeur à côté de celle qui la remplace.
- **Supprimer…** demande une confirmation et n’efface que la ligne du registre.
- Un numéro générique, comme « To be filled by O.E.M. », est refusé.

## Dans Supervision

Dans **Personnaliser**, les indicateurs « Parc · … » reprennent ces listes. Le modèle de tableau **Renouvellement et support** en réunit huit. Les postes sans mesure se lisent sous le nombre, avant la part du périmètre. Un widget qui a besoin du relevé étendu affiche un bouton pour le lire et ne montre jamais 0 à la place.

## Réglages

- **Réglages → Fonctionnalités** : « Relevé étendu du parc » et « Analyses du parc ». Coupé, le relevé étendu est aussi refusé par le moteur de la console. Couper la page **Analyse du parc** retire aussi le bouton **Analyses** de Postes et ses lignes de Ctrl + K.
- **Réglages**, **Fonctionnalités**, **Analyse** : une case par recherche, plus la page entière.
- Dans **Réglages**, **Fonctionnalités** : Garanties, Comparaison des postes, Dossier de sortie d’un poste.
- Dans **Fonctionnalités** : « Repérer une machine sous deux noms » (Parc) et « Écarts entre WAPT et l’annuaire » (Annuaire). Coupées, les vues et leurs boutons disparaissent, et la console refuse la lecture des écarts.

## Essais à faire sur un serveur de recette

Les essais utilisent des données fictives et un serveur simulé. Avant de généraliser, vérifiez :

- les noms des colonnes détaillées et leur refus par un compte limité ;
- les champs de redémarrage, donnés par WAPT 2.7 seulement ;
- la recherche de logiciels et de correctifs sur un vrai parc, avec et sans WAPT Windows Update ;
- les clés d’audit réellement présentes ;
- les écarts avec l’annuaire, avec deux comptes aux délégations différentes.
