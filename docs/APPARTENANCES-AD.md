# Appartenances et retrait dans l’annuaire

## Comprendre un lien

Ouvrir une fiche à jour dans **Explorateur AD**, puis **Expliquer le lien**. Depuis un compte, saisir le groupe exact. Depuis un groupe, choisir le type de membre et saisir son compte exact. En cas d’homonymie, utiliser l’identifiant unique.

La console distingue les relations directes, le groupe principal et les chemins indirects. Le groupe principal est vérifié par son identifiant de sécurité (SID). Un compte lié uniquement par son groupe principal ne figure pas dans les membres directs et ne peut pas être retiré comme tel.

### Distinguer une liste vide d’une liste masquée

Une délégation restreinte peut cacher les membres d’un groupe ou les groupes d’un compte. Le serveur répond alors comme si la liste était vide. Après la relecture d’une fiche, la mention placée sous **Groupes directs** ou **Membres directs** précise ce qui a été établi.

| Mention | Ce que vous pouvez conclure |
| --- | --- |
| Aucune mention | La liste visible est complète dans le périmètre géré. Une liste à zéro est réellement vide sur ce contrôleur. |
| Liste non accessible au compte actif | Les autorisations de la fiche ne donnent pas la lecture de ces liens. Des liens peuvent exister. L’ajout, le retrait, le déplacement et la suppression qui dépendent de cette liste sont bloqués. |
| Aucun lien visible. Le droit de lire cette liste n’a pas pu être établi. | Les autorisations relues ne permettent pas de trancher. Vérifiez avec un compte habilité avant une suppression. |
| Liste partielle ou indisponible dans ce périmètre | Des liens sortent du périmètre géré ou la réponse est incomplète. |

La lecture des groupes ou des membres imbriqués applique la même règle à chaque étape. Elle s’annonce partielle dès qu’un droit de lecture manque.

La même prudence vaut pour les gestes sur un groupe.

- **Groupes parents masqués.** Avant un ajout ou un retrait, la console vérifie que le groupe n’est pas lui-même membre d’un autre. Si votre compte ne peut pas lire ses parents, le changement est refusé.
- **Lien non prouvé.** Quand la lecture des membres reste indéterminée, un premier ajout reste possible et le contrôleur le vérifie après l’écriture. En revanche, une absence non prouvée ne sert jamais à conclure qu’un retrait a eu lieu. Le reçu reste à contrôler.

### Retrouver les comptes ayant un groupe principal donné

1. Dans **Explorateur AD**, ouvrez le groupe et relisez sa fiche. Choisissez **Lire les membres par groupe principal**. Cette recherche complète **Lire les membres imbriqués** et inclut les comptes que vous n’avez pas encore consultés.
2. Dans **Membres par groupe principal**, vérifiez la date, le total et les éventuels liens non vérifiables. Utilisez **Filtrer les relations** pour chercher dans les chemins des comptes, puis **Précédente** et **Suivante** pour parcourir les résultats par pages de 40.
3. Cliquez sur le chemin d’un compte pour en ouvrir l’aperçu après vérification de son identité. Pour actualiser les résultats, relancez la lecture du groupe principal. **Fermer la liste** ou relire la fiche du groupe efface les résultats. Cette liste reste en mémoire, sans sauvegarde ni export.

La recherche LDAP porte sur les utilisateurs et ordinateurs visibles dans le périmètre géré. La console reconstitue le SID du groupe principal à partir du SID de chaque compte et de `primaryGroupID`. Elle compare le SID complet pour distinguer deux domaines qui utilisent le même numéro de groupe. Elle vérifie aussi l’identité, le chemin et la révision du groupe avant et après la recherche. Les comptes peuvent avoir changé entre deux pages.

La console lit jusqu’à 500 entrées par page LDAP. Elle signale une lecture partielle si elle atteint 20 000 entrées ou 4 Mio de chemins, ou si des liens restent invérifiables. Si le groupe change pendant la recherche ou que le délai de 30 secondes est dépassé, la lecture est abandonnée. Devant une liste vide, vérifiez le filtre, le périmètre et les droits de lecture.

### Consulter les observations de la session

Sur la fiche relue d’un groupe, **Comptes ayant ce groupe principal** rapproche les lectures volontaires de groupes, les explications de lien et les comparaisons de la session. Le rapprochement exige le GUID et le chemin du groupe. Un homonyme recréé ou une identité manquante laisse le résultat indéterminé. Le filtre des membres s’applique aussi à cette liste. Chaque ligne indique le type de compte et sa date de lecture.

Cette vue locale montre au plus 128 comptes distincts dont la dernière observation remonte à moins de 30 minutes. Les données restent en mémoire de session, sans sauvegarde ni export. Une simple consultation de la fiche du compte ne suffit pas. Pour actualiser un compte, utilisez **Expliquer le lien** ou **Lire les groupes imbriqués**. Une liste vide ne prouve aucune absence dans l’annuaire.

### Repérer les groupes à privilèges

Sur la fiche relue d’un compte, choisissez **Lire les groupes imbriqués** pour examiner les chemins directs, indirects et ceux qui passent par le groupe principal. Utilisez **Expliquer le lien** pour cibler un groupe. Les indicateurs distinguent trois cas.

- **Groupes à privilèges reconnus par SID** identifie les groupes d’administration connus dont le SID correspond.
- **Groupes à vérifier par protection ou par nom** signale un nom connu ou l’attribut `adminCount` à 1. Cet attribut peut subsister après un changement d’appartenance.
- **Groupes sans SID vérifiable** indique les groupes dont la classification par identifiant reste incertaine.

Ces repères ne couvrent pas tous les groupes ayant reçu une délégation spécifique. Ils ne déterminent aucun droit effectif sur une ressource.

La [vérification transitive](https://learn.microsoft.com/en-us/powershell/module/activedirectory/about/about_activedirectory_filter#example-11---search-the-ancestry-of-an-object) complète un chemin observé hors groupe principal. Elle interroge uniquement la fiche et le groupe par deux lectures ciblées, dans la limite de 128 lectures par parcours, sans compter la relecture des autorisations. Une identité incertaine, un refus ou un parcours incomplet ne prouve aucune absence. **Comparer les groupes** distingue chemins identiques, chemins différents, liens observés d’un seul côté et résultats indéterminés.

### Vérifier les droits pour une opération

Dans **Explorateur AD**, dépliez **Quelles autorisations pour chaque opération ?**. Cette aide locale reste consultable sans contacter l’annuaire ni les postes. Si elle est masquée, vérifiez la préférence **Droits nécessaires par opération**.

1. Recherchez une opération, un droit ou un port. Affinez avec **Toutes les familles** et **Tous les effets**, puis cliquez sur un en-tête pour trier.
2. Vérifiez le profil affecté dans **Configuration → Comptes**, le droit requis et le transport. Le tableau distingue notamment le renforcement d’un compte, la suppression d’un objet sans enfant et la lecture des services ou de la réplication d’un contrôleur. **Activée** et **Masquée** décrivent les préférences de la console. L’accès dépend de la délégation sur la cible.
3. Ouvrez **Comprendre les contrôles et les transports** pour interpréter les [ports habituels de Windows](https://learn.microsoft.com/en-us/troubleshoot/windows-server/networking/service-overview-and-network-port-requirements). La consultation ne teste aucune connexion.
4. **Copier le CSV visible** place dans le presse-papiers les en-têtes et les lignes filtrées dans l’ordre affiché, sans identité de session. Collez le résultat dans un tableur privé. **Réinitialiser les filtres** rétablit la liste complète.

### Lire la délégation sur une fiche

Les indices de délégation concernent le compte qui a relu la fiche. Ils ne donnent aucune autorisation. Sur la fiche relue d’un utilisateur, d’un ordinateur ou d’un groupe, **Propriétaire et autorisations de la fiche → Lire la délégation** affiche le SID du propriétaire, la protection contre l’héritage automatique et les nombres d’autorisations et de refus directs, hérités ou destinés aux seuls descendants. La [lecture du descripteur](https://learn.microsoft.com/en-us/previous-versions/windows/desktop/ldap/ldap-server-sd-flags-oid) porte sur cet objet uniquement. Le serveur doit confirmer le même GUID et le même chemin. Une liste absente ou illisible laisse le résultat inconnu. Les bénéficiaires et les règles brutes ne sont jamais affichés. Ce résumé disparaît au prochain affichage. Il ne calcule aucun droit effectif et ne modifie aucune permission.

Pour interpréter les compteurs, vérifiez le profil **Annuaire** et la date de la fiche. La synthèse distingue les entrées visant l’objet de celles qui visent uniquement les descendants. Elle rappelle l’indication d’écriture de la fiche pour les membres directs du groupe ou l’activation du compte. La liste des prérequis par opération reste consultable sans tester les accès.

### Vérifier les stratégies et les contrôleurs

**Stratégie du compte** lit jusqu’à six liens par unité, sur six unités du périmètre. Depuis une fiche utilisateur ou un poste de travail géré, la synthèse distingue liens directs, héritage possible, bloqué ou inconnu, liens désactivés et [liens imposés](https://learn.microsoft.com/en-us/windows-server/identity/ad-ds/manage/group-policy/group-policy-scope). Les lectures partielles sont signalées. L’identité et la version de la fiche sont relues avant et après. Les règles de mot de passe restent propres à la fiche utilisateur. La lecture des liens ne contacte pas le poste. Les filtres et le résultat réellement appliqué restent à vérifier séparément. Pour une unité entière, ouvrez [Stratégies de l’unité](ANNUAIRE-AU-QUOTIDIEN.md#stratégies-dune-unité).

Sur la fiche d’un poste, après la lecture, ouvrez **Comparer avec un constat du poste**. Indiquez le nom court ou DNS correspondant à la fiche, la date du relevé et jusqu’à 100 noms ou GUID de stratégies ordinateur appliquées, un par ligne. Laissez le rapport complet sur le poste. La console distingue les homonymes, les liens désactivés ou bloqués et les observations sans correspondance. Pour un homonyme, préférez le GUID entre accolades ou sans accolades. Le relevé du technicien reste déclaratif et distinct de la lecture AD. La comparaison est locale et sans commande. Fermer ou relire la fiche, ou actualiser la stratégie, efface le constat.

**État des contrôleurs** donne une ligne par contrôleur, dans la limite de 16 sources : réponse, horloge, puis services et réplication si vous les avez lus. Les dix derniers relevés de la session sont gardés. Un relevé peut rester partiel même si chaque contrôleur contacté répond. Vérifiez le PDC, les indicateurs incomplets, la synchronisation déclarée et les écarts d’horloge avec le poste. Une même dérive sur plusieurs sources invite à vérifier aussi l’heure locale. Rien n’est relancé ni réparé depuis cet écran.

### Comparer deux comptes

Sur la première fiche, ouvrez **Comparer les groupes directs** et cliquez sur **Définir comme référence A**. Ouvrez la fiche d’un autre compte du même type (deux utilisateurs ou deux ordinateurs) et cliquez sur **Choisir pour B**. Dans **Comparer les groupes**, choisissez **Relire et comparer les appartenances**.

Le compteur **Groupes à vérifier** attire l’attention sur les groupes signalés. **Observés d’un seul côté avec lecture comparable** compte parmi eux les groupes vus pour un seul des deux comptes lorsque les lectures permettent de conclure. Les chemins différents et les résultats indéterminés restent séparés.

Les deux chemins se lisent côte à côte. Repérez la première étape commune puis vérifiez les identités de chaque branche. La console signale les étapes impossibles à vérifier et les réponses partielles pour chaque compte. Un chemin court par groupe et par compte est conservé, dans la limite de six niveaux. Les autres chemins possibles et les droits effectifs sur une ressource restent à contrôler séparément.

## Préparer plusieurs changements

1. Vérifier un lien direct depuis une fiche de compte ou de groupe puis choisir **Préparer ce lien avec d’autres changements**. Répéter pour chaque paire, dans la limite de 25. Une paire ne figure qu’une fois.
2. Ouvrir **Changements de groupes**. Relire le compte, le groupe et le lien. Vérifier les deux identités, le sens et la délégation annoncée. Passer le lien en cas de doute.
3. Confirmer chaque opération séparément. Le contrôleur vérifie les protections et l’état du lien avant et après chaque écriture. Une réponse incertaine interrompt la série. Consulter les reçus et relire le lien avant toute autre intervention.
4. Si nécessaire, exporter le suivi dans un emplacement privé. Fermer la série efface les brouillons locaux. Les changements déjà vérifiés restent appliqués.

## Étudier un retrait

Sur une fiche de compte ou une unité sélectionnée, ouvrir **Étudier le retrait**, puis **Relire et examiner les dépendances**. Le diagnostic rapproche un compte des observations WAPT disponibles. Pour une unité, la console vérifie deux fois son identité et compte uniquement ses enfants directs visibles. Les exports contiennent des identifiants et restent confidentiels.

Le diagnostic ne déclenche aucune modification. Une désactivation exige son propre aperçu et sa confirmation. Le [retrait définitif](COMPTES-AD.md#supprimer-un-compte-désactivé-ou-une-unité-vide) est réservé aux comptes désactivés sans groupe direct et aux unités vides, après contrôle des dépendances et confirmation nominative. Pour annuler une création récente, rouvrir les reçus du même profil, actualiser la branche puis utiliser **Vérifier avant suppression**. L’unité doit être vide, inchangée, sans protection ni lien de stratégie et créée depuis moins de deux heures. Le reçu original, les identités de l’unité et du parent et la confirmation finale restent obligatoires.

## Suivre l’évolution d’un poste

1. Chargez le parc WAPT. Pour compléter le modèle et le système, consultez la fiche **Inventaire WAPT** du poste avant la collecte. La dernière fiche technique concordante de cette session peut fournir le processeur, la mémoire et l’architecture. Une actualisation du parc efface cette lecture technique en mémoire.
2. Préparez une collecte depuis l’explorateur AD et relisez les postes voulus. La collecte réutilise l’inventaire chargé sans interroger le poste. Une identité ambiguë, une incohérence d’unité ou une lecture incomplète interrompt la comparaison.
3. Dans **Détails et historique**, ouvrez **Historique matériel et système**. Les dix dernières mesures disponibles pour cette fiche sont présentées dans l’ordre chronologique. Les mesures partagent une réserve locale de 500 entrées avec les autres collectes. La date d’inventaire WAPT peut être antérieure à la collecte.

Les écarts portent uniquement sur les champs présents lors des deux mesures consécutives, à GUID AD et UUID WAPT concordants. Un nouvel UUID ouvre une nouvelle série. L’historique conserve une empreinte de rapprochement dans l’espace privé. Le résumé matériel ne présente ni GUID, ni UUID, ni numéro de série. Un écart peut traduire une correction d’inventaire. Il ne prouve aucun remplacement physique.
