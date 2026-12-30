# Appartenances et retrait dans l’annuaire

## Comprendre un lien

Ouvrir une fiche à jour dans **Explorateur AD**, puis **Expliquer le lien**. Depuis un compte, saisir le groupe exact. Depuis un groupe, choisir le type de membre et saisir son compte exact. En cas d’homonymie, utiliser l’identifiant unique.

La console distingue les relations directes, le groupe principal et les chemins indirects. Le groupe principal est vérifié par SID. La vérification inverse porte sur le compte demandé. La liste descendante des membres directs ne recense pas tous les comptes dont ce groupe est le groupe principal.

La [vérification transitive](https://learn.microsoft.com/en-us/powershell/module/activedirectory/about/about_activedirectory_filter#example-11---search-the-ancestry-of-an-object) complète un chemin observé hors groupe principal. Elle interroge uniquement la fiche et le groupe par deux lectures ciblées, dans la limite de 128 lectures par parcours. Une identité incertaine, un refus ou un parcours incomplet ne prouve aucune absence. **Comparer les groupes** distingue chemins identiques, chemins différents, liens observés d’un seul côté et résultats indéterminés.

Les indices de délégation concernent le compte qui a relu la fiche. Ils ne donnent aucune autorisation. Sur la fiche relue d’un utilisateur, d’un ordinateur ou d’un groupe, **Propriétaire et autorisations de la fiche → Lire la délégation** affiche le SID du propriétaire, la protection contre l’héritage automatique et les nombres d’autorisations et de refus directs, hérités ou destinés aux seuls descendants. La [lecture du descripteur](https://learn.microsoft.com/en-us/previous-versions/windows/desktop/ldap/ldap-server-sd-flags-oid) porte sur cet objet uniquement. Le serveur doit confirmer le même GUID et le même chemin. Une liste absente ou illisible laisse le résultat inconnu. Les bénéficiaires et les règles brutes ne sont jamais affichés. Ce résumé disparaît au prochain affichage. Il ne calcule aucun droit effectif et ne modifie aucune permission.

La stratégie d’un utilisateur montre jusqu’à six liens par unité, sur six unités du périmètre. Elle distingue héritage possible, bloqué ou inconnu et [liens imposés](https://learn.microsoft.com/en-us/windows-server/identity/ad-ds/manage/group-policy/group-policy-scope). L’application effective au poste reste à vérifier séparément.

### Comparer deux comptes

Les deux chemins se lisent côte à côte. Repérez la première étape commune puis vérifiez les identités de chaque branche. La console signale les étapes impossibles à vérifier et les réponses partielles pour chaque compte. Un chemin court par groupe et par compte est conservé, dans la limite de six niveaux. Les autres chemins possibles et les droits effectifs sur une ressource restent à contrôler séparément.

## Préparer plusieurs changements

1. Vérifier un lien direct depuis une fiche de compte ou de groupe puis choisir **Préparer ce lien avec d’autres changements**. Répéter pour chaque paire, dans la limite de 25. Une paire ne figure qu’une fois.
2. Ouvrir **Changements de groupes**. Relire le compte, le groupe et le lien. Vérifier les deux identités, le sens et la délégation annoncée. Passer le lien en cas de doute.
3. Confirmer chaque opération séparément. Le contrôleur vérifie les protections et l’état du lien avant et après chaque écriture. Une réponse incertaine interrompt la série. Consulter les reçus et relire le lien avant toute autre intervention.
4. Si nécessaire, exporter le suivi dans un emplacement privé. Fermer la série efface les brouillons locaux. Les changements déjà vérifiés restent appliqués.

## Étudier un retrait

Sur une fiche de compte ou une unité sélectionnée, ouvrir **Étudier le retrait**, puis **Relire et examiner les dépendances**. Le diagnostic rapproche un compte des observations WAPT disponibles. Pour une unité, la console vérifie deux fois son identité et compte uniquement ses enfants directs visibles. Les exports contiennent des identifiants et restent confidentiels.

Le diagnostic ne déclenche aucune modification. Une désactivation exige son propre aperçu et sa confirmation. La suppression de comptes et celle d’unités préexistantes restent exclues. Pour annuler une création récente, rouvrir les reçus du même profil, actualiser la branche puis utiliser **Vérifier avant suppression**. L’unité doit être vide, inchangée, sans protection ni lien de stratégie et créée depuis moins de deux heures. Le reçu original, les identités de l’unité et du parent et la confirmation finale restent obligatoires.
