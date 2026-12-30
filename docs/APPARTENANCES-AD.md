# Appartenances et retrait dans l’annuaire

## Comprendre un lien

Ouvrir une fiche à jour dans **Explorateur AD**, puis **Expliquer le lien**. Depuis un compte, saisir le groupe exact. Depuis un groupe, choisir le type de membre et saisir son compte exact. En cas d’homonymie, utiliser l’identifiant unique.

La console distingue les relations directes, le groupe principal et les chemins indirects. Le groupe principal est vérifié par SID. La liste descendante des membres directs ne recense pas les comptes liés uniquement par leur groupe principal.

Sur la fiche relue d’un groupe, **Comptes ayant ce groupe principal** rapproche les lectures volontaires de groupes, les explications de lien et les comparaisons de la session. Le rapprochement exige le GUID et le chemin du groupe. Un homonyme recréé ou une identité manquante laisse le résultat indéterminé. Le filtre des membres s’applique aussi à cette liste. Chaque ligne indique le type de compte et sa date de lecture.

Cette vue locale montre au plus 128 comptes distincts dont la dernière observation remonte à moins de 30 minutes. Les données restent en mémoire de session, sans sauvegarde ni export. Une simple consultation de la fiche du compte ne suffit pas. Pour actualiser un compte, utilisez **Expliquer le lien** ou **Lire les groupes imbriqués**. Une liste vide ne prouve aucune absence dans l’annuaire.

La [vérification transitive](https://learn.microsoft.com/en-us/powershell/module/activedirectory/about/about_activedirectory_filter#example-11---search-the-ancestry-of-an-object) complète un chemin observé hors groupe principal. Elle interroge uniquement la fiche et le groupe par deux lectures ciblées, dans la limite de 128 lectures par parcours. Une identité incertaine, un refus ou un parcours incomplet ne prouve aucune absence. **Comparer les groupes** distingue chemins identiques, chemins différents, liens observés d’un seul côté et résultats indéterminés.

Les indices de délégation concernent le compte qui a relu la fiche. Ils ne donnent aucune autorisation. Sur la fiche relue d’un utilisateur, d’un ordinateur ou d’un groupe, **Propriétaire et autorisations de la fiche → Lire la délégation** affiche le SID du propriétaire, la protection contre l’héritage automatique et les nombres d’autorisations et de refus directs, hérités ou destinés aux seuls descendants. La [lecture du descripteur](https://learn.microsoft.com/en-us/previous-versions/windows/desktop/ldap/ldap-server-sd-flags-oid) porte sur cet objet uniquement. Le serveur doit confirmer le même GUID et le même chemin. Une liste absente ou illisible laisse le résultat inconnu. Les bénéficiaires et les règles brutes ne sont jamais affichés. Ce résumé disparaît au prochain affichage. Il ne calcule aucun droit effectif et ne modifie aucune permission.

Pour interpréter les compteurs, vérifiez le profil **Annuaire** et la date de la fiche. La synthèse distingue les entrées visant l’objet de celles qui visent uniquement les descendants. Elle rappelle l’indication d’écriture de la fiche pour les membres directs du groupe ou l’activation du compte. La liste des prérequis par opération reste consultable sans tester les accès.

### Vérifier les stratégies et les contrôleurs

**Stratégie du compte** lit jusqu’à six liens par unité, sur six unités du périmètre. Depuis une fiche utilisateur ou un poste de travail géré, la synthèse distingue liens directs, héritage possible, bloqué ou inconnu, liens désactivés et [liens imposés](https://learn.microsoft.com/en-us/windows-server/identity/ad-ds/manage/group-policy/group-policy-scope). Les lectures partielles sont signalées. L’identité et la version de la fiche sont relues avant et après. Les règles de mot de passe restent propres à la fiche utilisateur. La lecture des liens ne contacte pas le poste. Les filtres et le résultat réellement appliqué restent à vérifier séparément.

Sur la fiche d’un poste, après la lecture, ouvrez **Comparer avec un constat du poste**. Indiquez le nom court ou DNS correspondant à la fiche, la date du relevé et jusqu’à 100 noms ou GUID de stratégies ordinateur appliquées, un par ligne. Laissez le rapport complet sur le poste. La console distingue les homonymes, les liens désactivés ou bloqués et les observations sans correspondance. Pour un homonyme, préférez le GUID entre accolades ou sans accolades. Le relevé du technicien reste déclaratif et distinct de la lecture AD. La comparaison est locale et sans commande. Fermer ou relire la fiche, ou actualiser la stratégie, efface le constat.

**État des contrôleurs** synthétise les réponses déjà demandées à Windows, dans la limite de 16 sources. Un relevé peut rester partiel même si chaque contrôleur contacté répond. Vérifiez le PDC, les indicateurs incomplets, la synchronisation déclarée et les écarts d’horloge avec le poste. Une même dérive sur plusieurs sources invite à vérifier aussi l’heure locale. Le relevé ne diagnostique pas les services Windows ni les partenaires de réplication.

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

## Suivre l’évolution d’un poste

1. Chargez le parc WAPT. Pour compléter le modèle et le système, consultez la fiche **Inventaire WAPT** du poste avant la collecte. La dernière fiche technique concordante de cette session peut fournir le processeur, la mémoire et l’architecture. Une actualisation du parc efface cette lecture technique en mémoire.
2. Préparez une collecte depuis l’explorateur AD et relisez les postes voulus. La collecte réutilise l’inventaire chargé sans interroger le poste. Une identité ambiguë, une incohérence d’unité ou une lecture incomplète interrompt la comparaison.
3. Dans **Détails et historique**, ouvrez **Historique matériel et système**. Les dix dernières mesures disponibles pour cette fiche sont présentées dans l’ordre chronologique. Les mesures partagent une réserve locale de 500 entrées avec les autres collectes. La date d’inventaire WAPT peut être antérieure à la collecte.

Les écarts portent uniquement sur les champs présents lors des deux mesures consécutives, à GUID AD et UUID WAPT concordants. Un nouvel UUID ouvre une nouvelle série. L’historique conserve une empreinte de rapprochement dans l’espace privé. Le résumé matériel ne présente ni GUID, ni UUID, ni numéro de série. Un écart peut traduire une correction d’inventaire. Il ne prouve aucun remplacement physique.
