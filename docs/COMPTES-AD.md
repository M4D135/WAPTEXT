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
- Pour une unité, seule l’annulation de sa création récente peut être proposée. Une unité apparemment vide peut contenir des objets invisibles au profil utilisé. Le contrôleur vérifie encore le reçu du même profil, le parent, le délai de deux heures, les modifications, les protections et l’absence de contenu. L’annulation est définitive.

Après validation du retrait, cochez les deux contrôles dans les deux minutes. **Relire et préparer** compare les observations et ouvre l’aperçu habituel. Toute nouvelle tentative demande un nouveau diagnostic. La confirmation reste distincte. Consultez le reçu après intervention. Aucune suppression de compte n’est proposée.

## Corriger une fiche

**Attributs techniques de la fiche** affiche les noms LDAP, les valeurs lisibles et les limites de saisie, y compris pour un compte désactivé. Les informations professionnelles supplémentaires sont demandées uniquement à l’ouverture du détail utilisateur. Elles comprennent le prénom, le nom de famille, les initiales, l’organisation, l’adresse, la ville, la région et le code postal. Le nom de famille est distinct du nom commun et de l’identifiant Windows.

### Rechercher et corriger un attribut

Cliquez sur un en-tête pour trier les lignes. Le filtre recherche un nom LDAP, un libellé ou une valeur, sans nouvelle lecture réseau. **Copier les lignes visibles** place le résultat filtré dans le presse-papiers. Vérifiez le contenu avant de le partager. L’identité de l’objet est affichée au format GUID et sous la forme des 16 octets échappés pour LDAP. Les valeurs techniques sans éditeur restent en lecture seule.

Dans la colonne de droite, **Corriger** ouvre directement le champ choisi. La console n’accepte que les noms d’attributs et formats prévus sur la fiche. Elle ne permet ni l’écriture d’un attribut libre, ni la modification d’octets binaires. Pour les responsables, saisissez l’identifiant Windows de la personne.

Pour les téléphones, mobiles et télécopies supplémentaires, la console reprend les valeurs déjà lues. Conservez les numéros inchangés et séparez les entrées par un point-virgule. Chaque liste accepte au plus 16 numéros de 64 caractères. Par exemple, pour passer de `01 ; 02` à `01 ; 03`, remplacez uniquement `02`. Le serveur reçoit le retrait de cette valeur et l’ajout de la nouvelle dans une même opération. Les changements de plusieurs numéros et les doublons sont refusés. **Effacer** permet de retirer le dernier numéro. Les mobiles et les télécopies principaux disposent aussi de leur propre champ.

**Corriger plusieurs champs** prépare un tableau avant/après à partir des attributs autorisés. Pour retirer une valeur, laissez le champ vide et cochez **Effacer**. L’aperçu exige une même révision initiale. Après chaque confirmation, **Relire le champ suivant** vérifie les corrections précédentes, le contrôleur, la valeur d’origine et les liens éventuels. Un conflit arrête le brouillon. Chaque étape expire après deux minutes. Les corrections déjà vérifiées restent acquises.

## Créer une unité et déplacer un objet

Sélectionnez le parent dans l’arbre, puis ouvrez **Créer une sous-unité**. **Adresse et bureau** permet d’ajouter bureau, rue, ville, région et code postal. Le contrôle relit chaque valeur renseignée après création. Si la protection contre la suppression est obligatoire, cochez le contrôle préalable du parent et vérifiez le résultat sur l’unité créée. La console ne modifie aucune autorisation.

Dans **Déplacer l’utilisateur**, sélectionnez une autre unité gérée dans l’arbre. Le nouveau nom commun facultatif est contrôlé avec la destination. Le déplacement et le changement de CN font partie de la même demande. La vérification contrôle le GUID, le nom, le chemin et l’identifiant du compte. Les références à l’ancien chemin peuvent cesser de fonctionner.

**Déplacer le groupe de distribution vide** requiert une fiche complète, sans membre ni groupe parent. La vérification exclut les groupes protégés, les groupes de sécurité et les groupes principaux détectés dans le périmètre géré. Le nom, le type et l’identifiant sont conservés. Contrôlez les permissions héritées dans la destination.

## Vérifier les options de sécurité du compte

Sur une fiche utilisateur, ouvrez **Options de sécurité du compte**. Les neuf indicateurs affichés sont issus de [userAccountControl](https://learn.microsoft.com/fr-fr/troubleshoot/windows-server/active-directory/useraccountcontrol-manipulate-account-properties). Lorsqu’une correction est disponible, choisissez **Renforcer la protection** puis **Vérifier l’option**. Contrôlez l’identité, les conséquences indiquées et les valeurs avant et après. La confirmation demande de ressaisir le compte. Une nouvelle lecture est nécessaire si un indicateur a changé.

Chaque intervention modifie un seul indicateur. Les cinq corrections possibles consistent à interdire la délégation du compte, exiger un mot de passe, retirer l’autorisation de stockage réversible, exiger la préauthentification Kerberos ou retirer la restriction à DES. Prévenez l’utilisateur et vérifiez la compatibilité des services concernés. Le retrait d’une exemption d’expiration est une intervention distincte.

La carte à puce obligatoire et les deux options de délégation de services sont consultables uniquement. Le formulaire ne permet pas de désactiver une protection. Les comptes protégés, les comptes de service identifiés et les combinaisons inconnues sont exclus de ces corrections. Vous pouvez masquer et bloquer cette fonction dans les réglages de l’annuaire sous **Renforcer les options de sécurité du compte**.

## Rétablir l’expiration normale du mot de passe

Cette action individuelle retire uniquement l’exemption d’expiration d’un utilisateur ordinaire actif. Elle conserve le mot de passe actuel et les autres options. Prévenez l’utilisateur avant confirmation. Selon la stratégie du domaine et l’ancienneté du mot de passe, son renouvellement peut devenir immédiatement nécessaire. La console vérifie le résultat après écriture et ne permet pas de créer une exemption.

## Réinitialiser un mot de passe

La fenêtre Windows fournit un indice local de composition. **Mémoriser les règles** enregistre uniquement la longueur et le choix des symboles dans le profil Windows. La stratégie du domaine reste déterminante. Si la réinitialisation est vérifiée et que la fiche relue concorde et reste verrouillée, une seconde confirmation permet de déverrouiller le compte. Chaque opération a son propre reçu.
