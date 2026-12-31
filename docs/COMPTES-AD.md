# Intervenir sur des comptes AD

## Prioriser les comptes

Dans **Objets déjà lus**, filtrez les alertes par nom, unité ou type. Les compteurs utilisent la dernière apparition de chaque GUID dans les recherches de la session. Un compte peut cumuler plusieurs alertes. Les recherches partielles, les objets jamais consultés et les changements intervenus depuis la lecture limitent cette synthèse. Relisez une fiche avant de décider.

Dans **Espace local → Hors connexion**, **Comptes à traiter** utilise la dernière copie conservée ou celle que vous avez rétablie. Combinez une recherche et un filtre d’alerte, puis cliquez sur **Filtrer**. Les compteurs couvrent toutes les pages du résultat de la recherche. Ils excluent les groupes et les GUID absents, invalides ou répétés sur l’ensemble de la copie. Le filtre **État incomplet** inclut les comptes dont certains indicateurs manquent, notamment dans les anciennes copies.

Les échéances et les délais s’entendent à la date du relevé. Ouvrez un objet pour consulter les dates disponibles et retrouver les lectures de la même identité. Lors d’un recensement, la date affichée est celle de l’unité concernée. **Relire dans l’annuaire** demande une lecture en ligne de l’objet par GUID et type.

## Choisir une unité par écran

Dans **Explorateur AD**, choisissez une unité dans l’arbre puis ouvrez **Préférences par écran**. **Objets déjà lus** limite les alertes et la liste de la session aux chemins observés dans cette branche. **Alertes hors connexion** limite la vue de la copie aux objets de la branche. **Recensement** fixe séparément son unité de départ. Chaque choix inclut les sous-unités et reste dans l’espace privé du profil. L’unité d’ouverture de l’explorateur reste indépendante.

Pour retrouver tout le périmètre, sélectionnez la racine de l’arbre, ouvrez **Retirer une préférence par écran** et choisissez l’écran concerné. Classez ou abandonnez un recensement en cours avant de changer son point de départ.

## Relire les comptes de l’unité

Après avoir choisi **Alertes hors connexion**, ouvrez **Espace local → Hors connexion → Relire les comptes de cette unité**. La lecture couvre les utilisateurs et postes visibles dans la branche, indépendamment du filtre de la copie. Le chemin et le GUID de l’unité sont vérifiés avant et après lecture. Une réponse partielle, vide, ambiguë ou de plus de 2 000 comptes conserve la copie existante. Choisissez une branche plus précise si nécessaire.

Vérifiez les effectifs avant de classer le relevé. **Annuler** préserve les versions existantes. La confirmation place la nouvelle copie en tête et ouvre le filtre des comptes avec alerte. Trois copies sont conservées au maximum. L’absence d’un compte dans la copie ne prouve aucune suppression. Ces étapes n’écrivent rien dans l’annuaire.

## Préparer une série

Cochez jusqu’à 100 objets dans un relevé actuel. Contrôlez aussi les objets cochés hors du filtre. La sélection entière participe au bilan.

| Intervention | Cibles proposées |
| --- | --- |
| Réactivation | Utilisateurs et ordinateurs désactivés |
| Déverrouillage | Utilisateurs signalés verrouillés |
| Désactivation | Utilisateurs et ordinateurs actifs |
| Échéance | Utilisateurs actifs. Saisissez le dernier jour inclus en UTC ou cochez le retrait de l’échéance avec une date vide |
| Changement obligatoire | Utilisateurs actifs dont le mot de passe peut expirer et dont le changement reste à demander |

Chaque ligne demande une relecture et une confirmation individuelle. La cible et les valeurs viennent de l’aperçu natif. **Passer** écarte le compte. **Arrêter la série** préserve le bilan dans la fenêtre. **Reprendre les comptes non traités** impose de nouvelles lectures et exclut les comptes déjà envoyés ou passés. La fermeture du bilan abandonne cette reprise. Après un résultat incertain, consultez **Relevés et interventions** et vérifiez le compte. Le suivi exporté contient des identités et doit rester privé.

### Reprendre après fermeture

1. Avant le premier envoi, dans un relevé complet et actuel, ouvrez **Prévoir une reprise après fermeture** et choisissez **Conserver la progression**. Une seule liste de reprise peut être active par profil. L’espace local protégé conserve uniquement les identités et la date de préparation.
2. En cas d’interruption, vérifiez les reçus de la dernière intervention. WAPTEXT retire la cible de la liste **avant l’envoi**. Une interruption entre le retrait et l’envoi impose donc une vérification manuelle de la fiche. La console ne suppose jamais que la modification a réussi.
3. Relancez une recherche complète sur le même périmètre, puis choisissez **Vérifier une reprise**. Contrôlez les identités proposées. Une identité absente, déplacée, renommée ou ambiguë ou une liste modifiée dans une autre fenêtre bloque la reprise.
4. **Rétablir seulement la sélection** retire la liste conservée, remplace la sélection courante et remet à zéro les filtres locaux. Choisissez à nouveau l’action. Chaque compte reste soumis à sa propre vérification et confirmation. Activez de nouveau la conservation pour protéger la suite de ce travail.

Les sauvegardes locales excluent la liste de reprise. Une restauration conserve la progression actuelle, même à partir d’une ancienne copie. **Abandonner la reprise** retire uniquement cette liste, sans modifier l’annuaire ou les reçus.

## Étudier un retrait

Sur la fiche d’un compte ou dans l’unité sélectionnée, ouvrez **Étudier le retrait** puis **Relire et examiner les dépendances**. Exportez le diagnostic privé avant de poursuivre si vous devez conserver le constat. Il récapitule l’identité, les contrôles et les points à vérifier. Il ne contient pas la liste des appartenances et ne fait pas office de reçu.

- Pour un compte actif, vérifiez les groupes, les liens avec le parc et la reprise des accès nécessaires. Une lecture partielle, un rapprochement ambigu ou une délégation indéterminée bloquent la préparation depuis ce diagnostic. Si le parc est indisponible, contrôlez les affectations séparément.
- Pour une unité créée depuis moins de deux heures, vous pouvez encore annuler la création depuis le reçu du même profil. Le contrôle exige la même unité vide, inchangée et sans protection, sous le même parent.

**Relire et préparer** conserve le circuit de désactivation ou d’annulation. Validez les deux contrôles dans les deux minutes. L’aperçu et la confirmation restent séparés.

### Supprimer un compte désactivé ou une unité vide

Cette suppression est définitive dans la console. L’inventaire WAPT reste en place. Une unité apparemment vide peut contenir des objets invisibles à votre profil. Vérifiez les dépendances, les obligations de conservation et la procédure de récupération avec l’administrateur de l’annuaire.

1. Refaites le diagnostic après la désactivation. **Suppression définitive de cet objet** est réservée aux comptes ordinaires désactivés sans groupe direct et aux unités vides. Un objet protégé, un lien bloquant ou une identité incertaine empêche la préparation. Si votre compte ne peut pas lire les groupes de la cible, la suppression est refusée avec cette cause. Les autres objets qui la citent sans être visibles par votre compte ne peuvent pas être détectés.
2. Dans les deux minutes, confirmez l’autorisation de retrait et le contrôle de la sauvegarde. Saisissez `SUPPRIMER` puis choisissez **Vérifier avant suppression**. L’export du diagnostic ne constitue pas une sauvegarde.
3. Vérifiez le nom, le chemin complet et le parent. La confirmation nominative reste obligatoire. La console contrôle à nouveau le contrôleur, les identités et la révision. Elle ne demande jamais de suppression récursive.
4. Lisez le reçu. En cas de résultat incertain, contrôlez le parent et l’objet sur le même contrôleur avant toute nouvelle intervention.

## Corriger une fiche

**Attributs techniques de la fiche** affiche les noms LDAP, les valeurs lisibles et les limites de saisie, y compris pour un compte désactivé. Les informations professionnelles supplémentaires sont demandées uniquement à l’ouverture du détail utilisateur. Elles comprennent le prénom, le nom de famille, les initiales, l’organisation, l’adresse, la ville, la région et le code postal. Le nom de famille est distinct du nom commun et de l’identifiant Windows.

Avant tout envoi, la confirmation affiche les valeurs lues et celles qui seront écrites, avec le compte utilisé. Si une valeur de départ n’a pas pu être lue, elle est refusée. Voir [Avant de confirmer](CONSOLE.md#avant-de-confirmer).

### Rechercher et corriger un attribut

Cliquez sur un en-tête pour trier les lignes. Le filtre recherche un nom LDAP, un libellé ou une valeur, sans nouvelle lecture réseau. **Copier les lignes visibles** place le résultat filtré dans le presse-papiers. Vérifiez le contenu avant de le partager. L’identité de l’objet est affichée au format GUID et sous la forme des 16 octets échappés pour LDAP. Les valeurs techniques sans éditeur restent en lecture seule.

Dans la colonne de droite, **Corriger** ouvre directement le champ choisi. La console n’accepte que les noms d’attributs et formats prévus sur la fiche. Elle ne permet ni l’écriture d’un attribut libre, ni la modification d’octets binaires. Pour les responsables, saisissez l’identifiant Windows de la personne.

Pour les téléphones, mobiles et télécopies supplémentaires, la console reprend les valeurs déjà lues. Conservez les numéros inchangés et séparez les entrées par un point-virgule. Chaque liste accepte au plus 16 numéros de 64 caractères. Par exemple, pour passer de `01 ; 02` à `01 ; 03`, remplacez uniquement `02`. Le serveur reçoit le retrait de cette valeur et l’ajout de la nouvelle dans une même opération. Les changements de plusieurs numéros et les doublons sont refusés. **Effacer** permet de retirer le dernier numéro. Les mobiles et les télécopies principaux disposent aussi de leur propre champ.

**Corriger plusieurs champs** prépare un tableau avant/après à partir des attributs autorisés. Pour retirer une valeur, laissez le champ vide et cochez **Effacer**. L’aperçu exige une même révision initiale. Après chaque confirmation, **Relire le champ suivant** vérifie les corrections précédentes, le contrôleur, la valeur d’origine et les liens éventuels. Un conflit arrête le brouillon. Chaque étape expire après deux minutes. Les corrections déjà vérifiées restent acquises.

### Relire un champ technique sans le modifier

Sur la fiche relue d’un utilisateur, y compris désactivé, ouvrez **Relire un champ technique**, choisissez l’un des 18 champs du catalogue puis **Relire la valeur**. Aucune valeur n’est à saisir et aucune modification n’est préparée. Le résultat indique le nom LDAP, le type, la borne effective, l’écriture signalée par l’annuaire et la cause qui empêcherait une correction ici.

| Résultat affiché | Ce que vous pouvez conclure |
| --- | --- |
| Valeur présente | La valeur et sa longueur sont affichées. Une valeur trop longue est signalée sans être montrée. |
| Valeur absente | Votre compte peut lire ce champ et rien n’est enregistré sur ce contrôleur. |
| Valeur non accessible | Les autorisations de la fiche ne vous donnent pas la lecture. Une valeur peut exister. Demandez la délégation avant toute correction. |
| Aucune valeur visible | Les autorisations relues ne permettent pas de trancher. Ne concluez pas à une absence. |
| Champ absent du schéma | Cet annuaire ne définit pas ce champ. Les extensions dépendent souvent d’un autre produit installé dans le domaine. |
| Lecture sans résultat | La fiche a changé, la lecture a été arrêtée ou le contrôleur n’a pas répondu. |

Le résultat disparaît à la commande suivante et au changement de fiche, de compte, d’unité ou de page. Il ne rejoint ni le presse-papiers des lignes techniques, ni l’historique, ni les reçus, ni les copies. **Corriger ce champ** ouvre la correction sur le même champ quand rien ne la bloque.

La différence entre une valeur absente et une valeur masquée est calculée à partir des autorisations de la fiche et des identités de votre connexion, selon les [règles d’accès publiées par Microsoft](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-adts/8271b44d-a755-4872-a762-1ac57152099d). Ce calcul est vérifié sur un annuaire fictif. Contrôlez-le sur un domaine de recette avant de vous y fier pour une décision.

### Corriger une propriété LDAP à la demande

Sur la fiche d’un utilisateur actif, ouvrez **Corriger la fiche** et choisissez une entrée **LDAP** à la fin de la liste des champs. Le catalogue accepte `info`, `employeeID`, `employeeType` et les quinze noms exacts de `extensionAttribute1` à `extensionAttribute15`. Les extensions nécessitent un schéma compatible et une délégation d’écriture confirmée. Ne placez aucun secret dans ces champs.

1. Saisissez une valeur sur une seule ligne, limitée à 16 unités UTF-16 pour `employeeID` et 256 pour les autres champs. Pour supprimer une valeur, laissez la saisie vide et cochez **Effacer le champ**.
2. Cliquez sur **Vérifier la correction**. À l’aperçu puis avant l’envoi, la console vérifie le schéma du contrôleur pour la seule propriété choisie. Elle exige une définition unique de texte Unicode à valeur unique et contrôle les limites du schéma sur les deux valeurs. Un champ système, calculé, lié, désactivé, marqué confidentiel ou illisible bloque l’édition. Si la propriété paraît vide, une seconde requête ciblée doit confirmer son absence sur le même objet à la même révision. Une valeur que votre compte ne peut pas lire bloque la correction avec cette cause.
3. Contrôlez l’ancienne et la nouvelle valeur et vérifiez les règles de synchronisation qui peuvent dépendre de cette propriété. Après confirmation, le contrôleur d’écriture vérifie le changement. Le journal de la console ne conserve aucune des deux valeurs.

Ces propriétés sont exclues des lectures générales, des copies et des brouillons multiples. La fiche rafraîchie ne les affiche pas automatiquement. Un texte collé ou glissé qui dépasse la limite du champ est refusé en entier. La raison s’affiche au pied de page ou, dans une fenêtre superposée comme celle des profils, sous le champ. Rien n’est coupé à votre insu.

Dans **Fonctionnalités**, **Relire un champ technique** et **Corriger les champs techniques** se coupent séparément. Vous pouvez ainsi garder la lecture sans permettre l’écriture. Couper **Corriger les champs de la fiche** coupe aussi les champs techniques.

### Propriétés retenues, candidates et refusées

| Propriétés | Schéma publié par Microsoft | Décision |
| --- | --- | --- |
| `info`, `employeeID`, `employeeType`, `extensionAttribute1` à `extensionAttribute15` | Texte Unicode à valeur unique | Retenues. Le schéma de votre annuaire est relu à chaque aperçu et avant chaque envoi. |
| [`employeeNumber`](https://learn.microsoft.com/en-us/windows/win32/adschema/a-employeenumber), [`ipPhone`](https://learn.microsoft.com/en-us/windows/win32/adschema/a-ipphone), [`pager`](https://learn.microsoft.com/en-us/windows/win32/adschema/a-pager), [`homePhone`](https://learn.microsoft.com/en-us/windows/win32/adschema/a-homephone), [`wWWHomePage`](https://learn.microsoft.com/en-us/windows/win32/adschema/a-wwwhomepage) | Texte Unicode à valeur unique, de 64 à 2 048 unités selon le champ, sans borne publiée pour `ipPhone`. La page de `employeeNumber` ne cite aucune classe, le schéma de votre annuaire trancherait. | Candidates. Aucun besoin relevé à ce jour. Le circuit existant suffirait, avec la même délégation de lecture et d’écriture et la même relecture. |
| [`scriptPath`](https://learn.microsoft.com/en-us/windows/win32/adschema/a-scriptpath), [`profilePath`](https://learn.microsoft.com/en-us/windows/win32/adschema/a-profilepath), [`homeDirectory`](https://learn.microsoft.com/en-us/windows/win32/adschema/a-homedirectory) | Texte Unicode à valeur unique | Refusées. Elles désignent un script ou un partage utilisé à l’ouverture de session. |
| Propriétés inconnues, système, calculées, liées, binaires, confidentielles ou à plusieurs valeurs | Variable | Refusées par le contrôle du schéma, même si le nom figurait au catalogue. |

Pour demander une propriété, indiquez le geste métier, la personne qui l’utilise et un exemple fictif. Une ligne de catalogue sans besoin identifié élargirait les écritures sans service rendu.

## Créer une unité et déplacer un objet

Sélectionnez le parent dans l’arbre, puis ouvrez **Créer une sous-unité**. **Adresse et bureau** permet d’ajouter bureau, rue, ville, région et code postal. La rue d’une unité utilise l’attribut [`street`](https://learn.microsoft.com/en-us/windows/win32/adschema/a-street), seul prévu par le schéma pour ce type d’objet. Le contrôle relit chaque valeur renseignée après création. Si la protection contre la suppression est obligatoire, cochez le contrôle préalable du parent et vérifiez le résultat sur l’unité créée. La console ne modifie aucune autorisation.

Dans **Déplacer l’utilisateur**, sélectionnez une autre unité gérée dans l’arbre. Le nouveau nom commun facultatif est contrôlé avec la destination. Le déplacement et le changement de CN font partie de la même demande. La vérification contrôle le GUID, le nom, le chemin et l’identifiant du compte. Les références à l’ancien chemin peuvent cesser de fonctionner.

**Déplacer le groupe** accepte les groupes de sécurité ou de distribution ordinaires, avec une fiche complète, sans groupe parent et avec au plus 500 membres directs. La vérification contrôle les appartenances et exclut les groupes protégés ou principaux détectés dans le périmètre géré. Vérifiez la destination et les permissions héritées. Le nom, le type et l’identifiant sont conservés. Une lecture incomplète ou une liste de membres modifiée oblige à reprendre la vérification.

## Savoir quelles actions sont possibles

Sur la fiche d’un utilisateur ou d’un ordinateur, **Actions possibles sur ce compte** compare chaque action à l’état relu.

| Mention | Signification |
| --- | --- |
| Possible | L’état du compte convient. La ligne précise si l’écriture est signalée, inconnue ou impossible à vérifier depuis la fiche. |
| Refus probable | L’état convient, mais l’annuaire ne signale pas l’écriture pour votre compte ou ne donne aucune indication. L’aperçu exige cette délégation. |
| Suspendue | Un aperçu est déjà en attente. Confirmez-le ou annulez-le. |
| Indisponible | La cause est indiquée. Voir ci-dessous. |

Une action indisponible indique l’une de ces causes.

- L’état relu exclut l’action, par exemple un compte déjà actif, désactivé ou non verrouillé, un changement de mot de passe déjà exigé ou une carte à puce obligatoire.
- Une valeur nécessaire est illisible, comme les options, l’échéance, la date du dernier mot de passe ou le groupe principal. Demandez la délégation de lecture au lieu de recommencer.
- Le compte sort du circuit. C’est le cas d’un compte de service, d’un compte repris d’un autre domaine, d’un compte protégé ou réservé au système, d’une délégation Kerberos et d’un groupe principal inattendu. S’il est désactivé, la console peut le réactiver mais ne pourra plus le désactiver ensuite.
- Le poste se trouve hors de l’unité de gestion configurée, ou aucune unité de gestion n’est configurée.

Cette synthèse ne donne aucun droit. **L’appartenance à un groupe privilégié n’est vérifiée qu’à l’aperçu.** Une action « Possible » peut donc encore être refusée à cette étape. Chaque action contrôle de nouveau le compte et les droits avant son envoi.

## Vérifier les options de sécurité du compte

Sur une fiche utilisateur, ouvrez **Options de sécurité du compte**. Les neuf indicateurs affichés sont issus de [userAccountControl](https://learn.microsoft.com/fr-fr/troubleshoot/windows-server/active-directory/useraccountcontrol-manipulate-account-properties). Chaque ligne donne l’état relu et explique pourquoi une option est en place, en lecture seule ou à renforcer. Lorsqu’une correction est disponible, cochez une ou plusieurs mesures sous **Renforcer la protection**. Chaque case annonce le changement d’état et ses conséquences. Choisissez ensuite **Vérifier les options** et contrôlez l’identité, chaque effet et les valeurs avant et après. La confirmation demande de ressaisir le compte.

La console réunit les protections sélectionnées dans une seule écriture sur le compte relu. Les autres indicateurs sont conservés. Un indicateur modifié entre-temps, une délégation perdue, un changement de fiche ou une option devenue incompatible arrêtent la demande entière. Si l’état relu après l’envoi diffère de l’état demandé, la console le signale et ne renvoie rien. Les cinq corrections possibles consistent à interdire la délégation du compte, exiger un mot de passe, retirer l’autorisation de stockage réversible, exiger la préauthentification Kerberos ou retirer la restriction à DES. Prévenez l’utilisateur et vérifiez la compatibilité des services concernés. Le retrait d’une exemption d’expiration est une intervention distincte.

La carte à puce obligatoire et les deux options de délégation de services sont consultables uniquement. Le formulaire ne permet pas de désactiver une protection. Les comptes protégés, les comptes de service identifiés et les combinaisons inconnues sont exclus de ces corrections. Vous pouvez masquer et bloquer cette fonction dans les réglages de l’annuaire sous **Renforcer les options de sécurité du compte**.

## Rétablir l’expiration normale du mot de passe

Cette action individuelle retire uniquement l’exemption d’expiration d’un utilisateur ordinaire actif. Elle conserve le mot de passe actuel et les autres options. Prévenez l’utilisateur avant confirmation. Selon la stratégie du domaine et l’ancienneté du mot de passe, son renouvellement peut devenir immédiatement nécessaire. La console vérifie le résultat après écriture et ne permet pas de créer une exemption.

## Réinitialiser un mot de passe

La fenêtre Windows fournit un indice local de composition. **Mémoriser les règles** enregistre uniquement la longueur et le choix des symboles dans le profil Windows. La stratégie du domaine reste déterminante. Si la réinitialisation est vérifiée et que la fiche relue concorde et reste verrouillée, une seconde confirmation permet de déverrouiller le compte. Chaque opération a son propre reçu.
