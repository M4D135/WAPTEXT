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

## Corriger une fiche

**Corriger plusieurs champs** prépare un tableau avant/après à partir des attributs autorisés. Pour retirer une valeur, laissez le champ vide et cochez **Effacer**. L’aperçu exige une même révision initiale. Après chaque confirmation, **Relire le champ suivant** vérifie les corrections précédentes, le contrôleur, la valeur d’origine et les liens éventuels. Un conflit arrête le brouillon. Chaque étape expire après deux minutes. Les corrections déjà vérifiées restent acquises.

Dans **Déplacer l’utilisateur**, sélectionnez une autre unité gérée dans l’arbre. Le nouveau nom commun facultatif est contrôlé avec la destination. Le déplacement et le changement de CN font partie de la même demande. La vérification contrôle le GUID, le nom, le chemin et l’identifiant du compte. Les références à l’ancien chemin peuvent cesser de fonctionner.

## Réinitialiser un mot de passe

La fenêtre Windows fournit un indice local de composition. **Mémoriser les règles** enregistre uniquement la longueur et le choix des symboles dans le profil Windows. La stratégie du domaine reste déterminante. Si la réinitialisation est vérifiée et que la fiche relue concorde et reste verrouillée, une seconde confirmation permet de déverrouiller le compte. Chaque opération a son propre reçu.
