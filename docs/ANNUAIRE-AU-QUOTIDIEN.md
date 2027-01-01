# L’annuaire au quotidien

Accueillir une personne, préparer un départ, comprendre un compte, corriger une erreur. Chaque écriture suit le même chemin : aperçu, confirmation, envoi unique, relecture. Une donnée non lue s’affiche « – » ou « Inconnu ». Elle ne vaut jamais « aucun ».

| Je veux… | Où cliquer |
| --- | --- |
| Voir l’arbre, la liste et la fiche ensemble | Annuaire → **Explorateur AD** |
| Créer le compte d’un nouvel arrivant | Clic droit sur l’unité → **Créer un compte…** |
| Préparer le départ d’une personne | Clic droit sur le compte → **Préparer un départ…** |
| Donner à un compte les groupes d’un collègue | Fiche → **Aligner ses groupes** |
| Retrouver une liste de noms collée | Explorateur AD → **Coller une liste ou reprendre une sélection** |
| Défaire une modification | Annuaire → **Relevés et interventions** |
| Savoir qui a modifié un compte | Clic droit → **Qui l’a modifié** |
| Trouver les comptes à nettoyer ou à surveiller | Annuaire → **Hygiène** |
| Examiner un compte suspect | Fiche → **Incident de sécurité** |
| Savoir à quoi sert un groupe | Fiche du groupe → Groupes et membres |
| Renommer un poste et le changer d’unité | Annuaire → **Renommage** |
| Voir les stratégies d’une unité | Clic droit sur l’unité → **Stratégies liées** |
| Comparer deux copies ou deux unités | Annuaire → Espace local → **Écarts** |
| Lire une clé BitLocker | Agent WAPT → Boîte à outils → **Clé BitLocker** |
| Restaurer un compte ou un poste supprimé | Annuaire → **Corbeille** |

## Trois volets

À partir de 1 200 pixels de large, l’Explorateur AD montre l’arbre, la liste et la fiche côte à côte. Cliquez sur un nom : la fiche s’ouvre à droite et la liste ne bouge pas. Sur un écran plus étroit, la fiche passe devant. **Fermer la fiche** vous ramène à la ligne quittée.

- **F6** passe au volet suivant, **Maj + F6** au précédent. Les flèches passent d’un onglet de la fiche à l’autre.
- **Filtrer et trier** dit combien de filtres sont actifs. Une ligne **Portée** redit ce qui sera cherché avant de lancer la recherche.
- Ce qui concerne l’unité choisie est sous l’arbre, dans **Outils de l’unité**.
- Chaque liste est annoncée complète, partielle ou masquée. Une liste masquée affiche « – », jamais 0.

| Onglet de la fiche | Contenu |
| --- | --- |
| État | Âge du mot de passe, prochaine échéance, verrouillage, dernière connexion |
| Actions | Modifier, activer, désactiver, déplacer, mot de passe, options, départ |
| Groupes et membres | Groupes directs et imbriqués, membres, ajout, retrait, usages d’un groupe |
| Détails | Équipe, attributs, droits, stratégies, historique, incident |

Si plus de la moitié des informations clés manque, un bandeau propose **Relire avec un autre compte**.

## Accueillir une personne

Choisissez l’unité dans l’arbre, puis **Créer un compte dans cette unité**.

1. **Saisie.** Prénom, nom et identifiant Windows. Le compte modèle est facultatif.
2. **Vérifier avant création.** L’identifiant et le nom de connexion sont cherchés dans tout le domaine. Un identifiant déjà pris arrête tout. Dans le périmètre géré, les homonymes apparaissent avec leur compte et leur unité. Hors périmètre, seule leur présence est signalée.
3. **Modèle.** Fonction, service, bureau, adresse et responsable, une ligne chacun. **Ne pas copier** écarte une valeur. Ni groupe ni option de sécurité n’est copié.
4. **Créer le compte désactivé.** Vérifiez le tableau avant et après, puis recopiez l’identifiant Windows pour confirmer. WAPTEXT relit ensuite le compte.
5. **Mot de passe.** Il se saisit dans la fenêtre Windows habituelle. WAPTEXT ne le voit pas et ne le garde pas. Le compte reste désactivé.
6. **Groupes du modèle.** Chaque groupe se relit et se confirme seul, ou se passe.
7. **Compte rendu.** L’état de chaque étape et le sort de chaque groupe, sans mot de passe.

L’activation reste un geste à part, depuis la fiche. Un résultat incertain n’est jamais renvoyé : le parcours demande de contrôler l’unité.

## Préparer un départ

Ouvrez la fiche de la personne, onglet **Actions**, puis **Préparer un départ**. Rien n’est modifié à cette étape.

1. **Diagnostic.** État du compte, responsable, groupes directs et hérités, personnes qui dépendent de lui, postes où WAPT l’a vu. Ce qui n’a pas pu être lu est écrit en haut, et demande votre accord pour continuer.
2. **Désactivation.** Tout est relu juste avant. Si quelque chose a changé, rien ne se prépare et le nouveau diagnostic s’affiche.
3. **Groupes directs.** Une fois le compte désactivé, les retraits se confirment un par un.
4. **Relève.** Les postes et l’équipe sont à reprendre à part. La console ne réaffecte rien.
5. **Compte rendu.** Le diagnostic, le sort de chaque groupe et l’heure de chaque étape.

Le compte n’est jamais supprimé par ce parcours. Un poste vu par WAPT n’est pas une preuve d’affectation.

## Aligner les groupes

Sur la fiche du compte à modifier, choisissez **Aligner ses groupes**. Si vous avez déjà ouvert deux fiches, **Aligner A sur B** propose de modifier A en prenant B comme référence.

1. Saisissez l’identifiant du collègue et sélectionnez **Comparer à ce compte**. Si l’unité possède un modèle, **Comparer au modèle** permet de le choisir.
2. Cochez uniquement les ajouts ou retraits voulus. Rien n’est coché au départ. Une lecture incomplète des groupes directs bloque les retraits. Le groupe principal et les groupes protégés restent hors de la série.
3. Choisissez **Préparer les groupes cochés, un par un**. WAPTEXT relit les deux comptes. Si un groupe coché a changé, vérifiez la nouvelle comparaison.
4. Relisez chaque lien et confirmez-le séparément ou passez-le. Si la réponse manque, vérifiez le résultat dans l’annuaire avant de poursuivre. **Exporter la comparaison** conserve le bilan des écarts et des changements.

**Garder … comme modèle de …** mémorise la référence dans l’espace local pour l’unité et ses sous-unités. **Ne plus utiliser ce modèle** la retire. Ces commandes laissent l’annuaire intact. En lecture seule, vous pouvez comparer les comptes.

## Coller une liste

Dans **Explorateur AD**, ouvrez **Coller une liste ou reprendre une sélection** sous la recherche.

1. Collez au plus 200 lignes ou utilisez **Charger un fichier** pour lire un texte ou un CSV. Placez un compte, un nom, une adresse, un nom DNS, un GUID, un SID ou un chemin LDAP par ligne.
2. Choisissez le type attendu, puis **Chercher ces lignes**. Les lignes en double, ambiguës, illisibles ou incomplètes sont signalées. Une lecture partielle ne permet pas de conclure à une absence.
3. Contrôlez les objets cochés. La sélection contient au plus 100 objets distincts. Le résultat indique ceux qui dépassent cette limite. Vous pouvez l’enregistrer en texte ou en CSV.
4. Pour réutiliser cette sélection, donnez-lui un nom et choisissez **Garder**. Le profil Windows peut conserver 20 sélections. **Vérifier et reprendre** relit les identifiants uniques. Un compte renommé est signalé, un homonyme recréé ne prend pas sa place.

La reprise coche les objets sans lancer d’intervention. Elle reste disponible en lecture seule lorsque l’espace local et la sélection multiple sont actifs.

## Défaire une modification

Dans **Relevés et interventions**, un reçu vérifié porte **Préparer l’action inverse**. La console relit l’objet, puis ouvre l’aperçu habituel. Rien n’est envoyé avant votre confirmation.

| Modification | Inverse proposée |
| --- | --- |
| Ajout ou retrait d’un groupe | Retrait ou ajout du même groupe |
| Activation ou désactivation | L’inverse |
| Date d’expiration, attribut, responsable | La valeur d’avant |
| Changement d’unité | Retour dans l’unité d’origine |
| Changement de nom d’un poste | L’ancien nom, dans l’écran Renommage |
| Option de sécurité, déverrouillage, mot de passe, création, suppression | Aucune. Le reçu donne la raison |

Si la valeur a encore changé depuis, l’inverse est refusée. Les valeurs d’avant sont chiffrées dans votre profil Windows, trente jours et deux cents au plus. Pour les effacer, ouvrez **Données locales de ce profil → Reçus des modifications d’annuaire** et vérifiez l’aperçu.

## Qui a modifié ce compte

Sur une fiche relue, choisissez une période puis **Lire qui a modifié cet objet**. La console lit le journal de sécurité d’un contrôleur à la fois et dit combien ont été lus.

Chaque ligne donne la date, la modification, l’auteur et le contrôleur. Il faut le droit de lire ce journal, et que l’audit Windows soit actif. Un refus s’affiche. Il ne vaut pas « aucune modification ».

## L’équipe d’un responsable

Sur la fiche d’un utilisateur, onglet **Détails**, **Voir l’équipe** liste les comptes dont cette personne est le responsable. Un nom ouvre sa fiche. Le bouton « Revenir à », suivi du nom, rend la fiche précédente.

## À quoi sert ce groupe

Sur la fiche d’un groupe, onglet **Groupes et membres** : ses groupes parents, les objets qu’il gère et les unités dont les droits le nomment, parmi celles déjà chargées dans l’arbre.

La ligne **Non examiné** rappelle ce qui n’a pas été regardé : partages, imprimantes, applications, groupes locaux. Une liste vide ne prouve pas que le groupe ne sert plus.

## Garder l’annuaire propre

**Annuaire → Hygiène**. Choisissez la source, puis la liste.

| Source | Listes |
| --- | --- |
| Dernière recherche ou copie locale | Comptes inactifs, échéances proches, mot de passe sans expiration, verrouillés, désactivés, candidats au retrait, doublons |
| Copie locale d’un recensement | Unités vides, unités de même nom |
| Lecture de revue | Sans responsable, comptes à privilèges, comptes de service |

Chaque bouton donne deux nombres : les objets retenus et les objets **non vérifiables**. Une donnée absente ne place jamais un compte dans une liste.

- **Comptes à privilèges.** Groupe reconnu par son identifiant, protection par l’annuaire et nom à vérifier restent trois constats séparés. La liste signale aussi la délégation Kerberos et le mot de passe réversible. Aucun verdict automatique.
- **Comptes de service.** « Probable » quand un nom de service est enregistré, « À vérifier » quand seul le nom y fait penser. Les comptes gérés par Windows (gMSA) n’y figurent pas.
- **Suivre avec une sonde** prépare la sonde de supervision qui compte la même liste.

La dernière connexion connue de l’annuaire peut avoir quatorze jours de retard.

## Compte suspect

Sur la fiche, **Incident de sécurité** réunit l’état du compte, la dernière connexion, le mot de passe, les verrouillages, les groupes sensibles, la délégation et les modifications récentes. Une source « Non lu » a son bouton.

**Agir** mène aux gestes habituels : désactiver, renforcer les options, retirer d’un groupe. Chacun garde son aperçu et sa confirmation. Un compte protégé n’a aucun geste ici.

## Renommer et ranger un poste

L’écran **Renommage** montre le nom et l’unité dans un seul tableau, avant et après.

1. Choisissez le site et le service, ou saisissez le nom. Cochez **Ranger ensuite le poste dans l’unité choisie** s’il change d’unité.
2. **Vérifier** lit l’unité de destination, puis le nom.
3. **Renommer…** demande une première confirmation. Le nom est relu dans l’annuaire.
4. **Ranger…** s’active alors, avec sa propre confirmation.

Nom déjà pris, réponse perdue, unité remplacée : le parcours s’arrête et le poste reste où il est.

Pour plusieurs postes, l’onglet **Par lot** signale les noms en double avant de générer les fiches. **Corriger** change une ligne sans toucher aux autres. **Retirer les lignes en conflit** les enlève toutes.

## Stratégies d’une unité

Dans l’Explorateur AD, choisissez une unité, ouvrez **Stratégies de l’unité** puis **Lire les liens**. La lecture remonte jusqu’à six unités et dit si le lien est direct, hérité, imposé, bloqué ou désactivé. **Comparer les liens** montre ce qui diffère entre deux unités.

Un lien lu n’est pas une stratégie appliquée. Les filtres de sécurité, les filtres WMI, les liens du domaine et ceux des sites ne sont pas vérifiés.

## Comparer deux copies ou deux unités

**Annuaire → Espace local → Écarts** compare deux copies déjà gardées : qui est arrivé, parti ou a changé. **Comparer deux unités** le fait dans une même copie.

Un objet que l’autre copie ne pouvait pas voir est classé à part. Ce n’est ni une arrivée ni un départ. **Relire dans l’annuaire** ouvre la fiche actuelle.

## Santé des contrôleurs

Dans **État des contrôleurs**, chaque contrôleur tient sur une ligne : services, réplication et horloge. Les dix derniers relevés de la session montrent une dégradation. **Échecs répétés seulement** garde ceux qui échouent deux fois de suite.

Rien n’est relancé et rien n’est réparé depuis cet écran.

## Mots de passe locaux et clés BitLocker

**Windows LAPS.** Un seul compte à rebours : soixante secondes pour copier, puis trente avant de vider le presse-papiers. Chaque consultation laisse un reçu avec le poste, le compte et l’heure. Jamais le mot de passe.

**Ancien LAPS.** Seule la date d’expiration est lue, sans copie. L’ancien format n’enregistre pas le nom du compte.

**Clé BitLocker**, dans Agent WAPT → Boîte à outils :

1. **Lire les clés connues** affiche les identifiants et leurs dates, jamais les clés.
2. **Préparer la clé** en lit une seule. Elle reste masquée.
3. **Copier la clé** fonctionne une fois, pendant soixante secondes.

Changer de poste, d’écran ou de compte efface la clé. Rien n’est gardé. « Aucune clé visible » ne prouve pas qu’il n’y en a pas : ce droit de lecture se délègue à part.

## Corbeille de l’annuaire

**Annuaire → Corbeille**, puis **Lire la corbeille**. La liste donne l’objet, son ancienne unité et la date de suppression.

1. Choisissez la destination : **Ancienne unité de l’objet**, ou une unité déjà ouverte dans l’arbre.
2. **Restaurer…**, sur la ligne de l’objet, contrôle l’objet et la destination, puis affiche l’aperçu.
3. La confirmation demande de recopier le nom de l’objet. L’annuaire est relu après l’envoi.

Un seul objet revient à la fois. Une unité revient vide. Un compte revient dans son état d’avant, actif ou désactivé, avec ses groupes. La console refuse si la Corbeille n’est pas activée, si le nom est déjà repris ou si l’objet est protégé.

## Réglages

Dans **Configuration → Fonctionnalités**, rubrique Annuaire, chaque nouveauté se coupe séparément. Une fonction coupée est aussi refusée par le programme. Le mode **Lecture seule** garde les lectures et les exports, et refuse toutes les écritures.

## Droits à prévoir

| Pour… | Droit demandé au compte |
| --- | --- |
| Lire qui a modifié un objet | Lecture du journal de sécurité des contrôleurs |
| Créer un compte | Création d’utilisateurs dans l’unité |
| Lire une clé BitLocker | Lecture des objets de récupération |
| Lire la corbeille | Liste du conteneur des objets supprimés |
| Restaurer | Réanimation sur le domaine, création dans la destination |

## Limites

Ces parcours ont été essayés sur un annuaire fictif. Les délégations réelles, le journal de sécurité d’un vrai contrôleur, LAPS, BitLocker, la Corbeille et le presse-papiers de Windows restent à vérifier sur un domaine de recette. La liste des essais est dans [le mode d’emploi de l’annuaire](ANNUAIRE.md#rejouer-les-onze-contrôles-sur-un-annuaire-fictif).
