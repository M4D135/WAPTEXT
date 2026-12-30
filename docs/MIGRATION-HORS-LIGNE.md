# Importer un index hors ligne

Dans **Explorateur AD → Espace local → Migration hors ligne**, choisissez
**Activer l’import**. Collez le document JSON puis cliquez sur **Vérifier et
comparer**. L’import est désactivé par défaut. La configuration peut bloquer
cette fonction ou l’ensemble des copies hors connexion.

L’aperçu indique les GUID nouveaux ou déjà connus, les changements de type
ou de chemin, les homonymes et les champs écartés. La comparaison utilise
la copie locale la plus récente où chaque GUID apparaît. Vérifiez le profil
et le périmètre avant de confirmer. **Annuler** ne conserve aucune ligne.

Le lot reste séparé des copies, des campagnes et des fiches actives. Aucune
lecture ou écriture dans l’annuaire ne part de cet écran.

## Exemple fictif au format waptext-index v1

```json
{
  "format": "waptext-index",
  "version": 1,
  "profile": "Recette",
  "scope": { "base": "DC=example,DC=test" },
  "rows": [
    {
      "id": "22222222-2222-4222-8222-222222222222",
      "kind": "computer",
      "dn": "CN=PC1,DC=example,DC=test",
      "name": "PC1",
      "account": "PC1$",
      "dns": "pc1.example.test",
      "enabled": true,
      "locked": false
    }
  ]
}
```

## Préparer le document

- Utilisez un nom de profil de 1 à 64 caractères. Deux portées distinctes
  exigent deux noms de profil tant que les lots sont conservés.
- Indiquez dans `scope.base` le domaine sous forme de composants `DC`,
  précédés si besoin des unités `OU`. Le chemin `dn` de chaque objet doit
  commencer par `CN` et descendre de cette portée.
- Chaque ligne doit fournir un `id` au format GUID unique, un `kind`
  parmi `user`, `computer` et `group`, un `dn` et un `name`.
  Convertissez au préalable `objectGUID` en `id` et `samAccountName` en
  `account`.
- Les propriétés facultatives comprennent `account` et `dns` en texte,
  `enabled`, `locked` et `pwdExpired` en booléens. Pour `changed`,
  `lastLogon`, `accountUntil`, `pwdExpiry` et `accountExpiry`, les valeurs
  admises sont des textes courts ou des entiers non négatifs.
- Écartez tout secret avant le collage. L’assistant refuse les noms de
  champs sensibles qu’il reconnaît et ignore les autres propriétés hors
  format. Il ne peut pas détecter un secret placé dans un champ autorisé.
- Chaque document accepte jusqu’à 262 144 caractères et de 1 à 2 000 lignes,
  sous réserve des 4 Mio disponibles pour l’espace local complet.

## Conservation des lots

La liste montre le bilan de chaque import et un aperçu de dix lignes au
maximum par lot. **Rétablir en tête** change l’ordre des lots après
confirmation. Le lot précédent reste accessible. Au sixième import, l’aperçu
prévient du retrait du dernier lot de la liste.

Pour retirer les lots de l’espace local, ouvrez **Entretien** et sélectionnez
**Lots de migration hors ligne**. La purge laisse les sauvegardes antérieures
soumises à leur politique de conservation.
