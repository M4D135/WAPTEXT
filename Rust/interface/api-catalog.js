;(()=>{
 'use strict';
 // WAPT 2.6.1.17896, distribution officielle pour Debian. Inventaire des
 // routes déclarées par les sept modules du serveur, alias compris. HEAD
 // figure uniquement lorsqu'il est explicite. La 2.7.0.19718 a été relue route
 // par route : la fin du fichier porte seulement ce qui y change. Une route publiée peut rester
 // indisponible sur le serveur selon les modules et la configuration.
 // Les paramètres sont indicatifs. Les ACL déclarées peuvent être complétées
 // par des contrôles de périmètre, de signature ou de session. Une chaîne vide
 // ne vaut pas autorisation. Même un GET peut modifier des données.
 const source='https://wapt.tranquil.it/wapt/releases/wapt-2.6.1.17896-40b01e60/';
 const doc='https://www.wapt.fr/fr/doc-2.6/wapt-api.html';
 const entries=[];
 let section;
 function add(methods,path,kind,title,params,rights,requirements,file,line,documented=false){
  for(const method of methods.split(' ')){
   entries.push({method,path,title,section,kind,params,rights,requirements,
    source,file,line,version:'2.6.1',build:'2.6.1.17896',documentation:documented?doc:''})
  }
 }

 section="Parc";
 add("HEAD","/api/v3/hosts","system","En-têtes HTTP · Rechercher les postes et choisir les colonnes","","admin ou view","","server.py",2908);
 add("GET POST","/api/v3/hosts","read","Rechercher les postes et choisir les colonnes","uuid, columns, no_default_columns, limit, filter, not_filter, order_by, order_direction, groups, ad_groups, ad_site, organizational_unit, include_childs_ou, platform, reachable, has_errors, need_upgrade, trusted_certs_sha256, query_id","admin ou view","","server.py",2908);
 add("HEAD","/api/v1/hosts","system","En-têtes HTTP · Rechercher les postes et choisir les colonnes","","admin ou view","","server.py",2909,true);
 add("GET POST","/api/v1/hosts","read","Rechercher les postes et choisir les colonnes","uuid, columns, no_default_columns, limit, filter, not_filter, order_by, order_direction, groups, ad_groups, ad_site, organizational_unit, include_childs_ou, platform, reachable, has_errors, need_upgrade, trusted_certs_sha256, query_id","admin ou view","","server.py",2909,true);
 add("GET","/api/v3/host_data","read","Lire un champ ou un inventaire du poste","uuid et field requis (installed_packages, installed_softwares, wsusupdates, configurations, audit_data ou champ du poste). Pour audit_data également data_key, data_section, latest_only, limit","admin ou view","","server.py",3285);
 add("GET","/api/v1/host_data","read","Lire un champ ou un inventaire du poste","uuid et field requis (installed_packages, installed_softwares, wsusupdates, configurations, audit_data ou champ du poste). Pour audit_data également data_key, data_section, latest_only, limit","admin ou view","","server.py",3286,true);
 add("GET","/api/v3/usage_statistics","read","Consulter les statistiques du parc","","admin ou view","","server.py",3945);
 add("GET","/api/v1/usage_statistics","read","Consulter les statistiques du parc","","admin ou view","","server.py",3946,true);
 add("GET","/api/v3/reported_managed_hosts_count","read","Compter les postes gérés","","admin ou view","","server.py",2859);
 add("GET","/api/v3/groups","read","Lister les groupes WAPT","","admin ou view","","server.py",2428);
 add("GET","/api/v1/groups","read","Lister les groupes WAPT","","admin ou view","","server.py",2429,true);
 add("GET","/api/v3/get_ad_groups","read","Lister les groupes Active Directory signalés","","admin ou view","","server.py",2463);
 add("GET","/api/v3/get_ad_ou","read","Lister les unités d’organisation","","admin ou view","","server.py",2486,true);
 add("GET","/api/v3/get_ad_ou_split","read","Lire les composants des chemins des unités d’organisation","","admin ou view","","server.py",2515);
 add("GET","/api/v3/get_ad_sites","read","Lister les sites Active Directory","","admin ou view","","server.py",2552,true);
 add("GET POST","/api/v3/audit_data","read","Interroger les relevés d’audit des postes","host_uuids, section, keys, latest_only, limit","admin ou view ou update_audit_data","","server.py",3221);
 add("HEAD","/api/v3/update_hosts_audit_data","system","En-têtes HTTP · Mettre à jour les relevés d’audit","","admin ou update_audit_data","","server.py",4780);
 add("POST","/api/v3/update_hosts_audit_data","action","Mettre à jour les relevés d’audit","","admin ou update_audit_data","","server.py",4780);
 add("DELETE POST","/api/v3/delete_audit_datas","action","Supprimer des relevés d’audit","ids","admin ou update_audit_data","","server.py",4527);
 add("HEAD","/api/v3/hosts_delete","system","En-têtes HTTP · Retirer des postes ou leurs paquets","","admin ou unregister_host","","server.py",2682,true);
 add("POST","/api/v3/hosts_delete","action","Retirer des postes ou leurs paquets","uuids, filter, delete_inventory, delete_packages","admin ou unregister_host","","server.py",2682,true);

 section="Agents et tâches";
 add("GET POST","/api/v3/host_tasks_status","read","Consulter la file de tâches de l’agent","uuid, client_tasks_timeout","admin ou view","Socket.IO","server.py",3986);
 add("HEAD","/api/v3/trigger_host_action","action","En-têtes HTTP · Transmettre une action signée à des agents","","admin ou trigger_host_action ou trigger_host_upgrade","Socket.IO","server.py",4057);
 add("POST","/api/v3/trigger_host_action","action","Transmettre une action signée à des agents","uuid, uuids, organizational_units, include_childs_ou, notify_server, signature","admin ou trigger_host_action ou trigger_host_upgrade","Socket.IO","server.py",4057);
 add("GET","/api/v3/trigger_cancel_task","action","Demander l’annulation d’une tâche de l’agent","","admin ou trigger_host_action","Socket.IO","server.py",2173,true);
 add("GET POST","/api/v3/hosts_mac_broadcast","read","Lire les adresses de réveil des postes","uuids","admin ou view ou trigger_host_action","","server.py",2070);
 add("GET","/api/v3/connected_wol_relays","read","Lister les relais Wake-on-LAN connectés","","admin ou trigger_host_action","","server.py",4384);
 add("HEAD","/api/v3/trigger_wakeonlan","system","En-têtes HTTP · Envoyer une demande de réveil","","admin ou trigger_host_action","","server.py",2088,true);
 add("POST","/api/v3/trigger_wakeonlan","action","Envoyer une demande de réveil","uuids","admin ou trigger_host_action","","server.py",2088,true);
 add("GET POST","/api/v3/hosts_sid","system","Consulter les sessions des postes depuis le serveur","host_uuids","","Accès local","server.py",1945);
 add("HEAD","/api/v3/reset_hosts_sid","system","En-têtes HTTP · Réinitialiser les sessions de connexion des postes","","admin ou view","","server.py",1970);
 add("GET POST","/api/v3/reset_hosts_sid","action","Réinitialiser les sessions de connexion des postes","uuids","admin ou view","","server.py",1970);
 add("GET","/api/v3/update_hosts_sid_table","action","Actualiser la table de connexions du serveur","","","Accès local","server.py",2019);
 add("HEAD","/add_host","system","En-têtes HTTP · Enregistrer un agent","","","","server.py",389);
 add("POST","/add_host","action","Enregistrer un agent","uuid, host_info, get_configurations","","","server.py",389);
 add("HEAD","/add_host_kerberos","system","En-têtes HTTP · Enregistrer un agent avec Kerberos","","","","server.py",388);
 add("POST","/add_host_kerberos","action","Enregistrer un agent avec Kerberos","uuid, host_info, get_configurations","","","server.py",388);
 add("HEAD","/update_host","system","En-têtes HTTP · Transmettre un nouvel état du poste","","","","server.py",579);
 add("POST","/update_host","action","Transmettre un nouvel état du poste","uuid, host_info","","","server.py",579);

 section="Paquets";
 add("GET","/api/v3/packages","read","Chercher les paquets du dépôt local","q, dependencies, sections, newest_only","admin ou view","","server.py",707,true);
 add("GET","/api/v3/packages_list","read","Lire la liste des paquets de la base","available_only, exclude_sections","admin ou view","","server.py",749);
 add("GET","/api/v3/known_packages","read","Consulter les paquets connus","available_only, exclude_sections","admin ou view","","server.py",809,true);
 add("GET POST","/api/v3/get_unavailable_packages","read","Identifier les paquets indisponibles","Corps JSON contenant une liste de noms","admin ou view","","server.py",778);
 add("GET","/api/v3/latest_installed_package_version","read","Comparer les versions des postes et du dépôt","package","admin ou view","","server.py",856);
 add("HEAD","/api/v3/host_packages_filters","system","En-têtes HTTP · Lister les filtres de paquets utilisés par les postes","","admin ou view","","server.py",2867);
 add("GET","/api/v3/host_packages_filters","read","Lister les filtres de paquets utilisés par les postes","","admin ou view","","server.py",2867);
 add("GET","/api/v3/hosts_count_for_package","read","Compter les postes associés à un paquet","package_uuid","admin ou view","","server.py",3439);
 add("GET POST","/api/v3/hosts_for_package","read","Lister les postes associés à un paquet","package, limit","admin ou view","","server.py",3465,true);
 add("GET POST","/api/v3/packages_for_hosts","read","Lister les paquets des postes ciblés","host_uuids, sections, install_status, last_audit_status, reachable, limit","admin ou view","","server.py",3755);
 add("GET","/api/v3/get_stripped_package","read","Récupérer une version allégée du paquet","package_uuid","admin ou view","","server.py",1004);
 add("HEAD","/api/v3/merge_stripped_package","action","En-têtes HTTP · Réintégrer un paquet allégé","","admin ou edit_host_package ou edit_base_package ou edit_group_package ou edit_unit_package ou edit_wsus_package ou edit_profile_package ou edit_selfservice_package","","server.py",1125);
 add("POST","/api/v3/merge_stripped_package","action","Réintégrer un paquet allégé","old_package_uuid","admin ou edit_host_package ou edit_base_package ou edit_group_package ou edit_unit_package ou edit_wsus_package ou edit_profile_package ou edit_selfservice_package","","server.py",1125);
 add("HEAD","/api/v3/upload_packages","system","En-têtes HTTP · Publier des paquets sur le dépôt","","admin ou edit_host_package ou edit_base_package ou edit_group_package ou edit_unit_package ou edit_wsus_package ou edit_profile_package ou edit_selfservice_package","","server.py",1210);
 add("POST","/api/v3/upload_packages","action","Publier des paquets sur le dépôt","filesize, scanpackages","admin ou edit_host_package ou edit_base_package ou edit_group_package ou edit_unit_package ou edit_wsus_package ou edit_profile_package ou edit_selfservice_package","","server.py",1210);
 add("HEAD","/api/v3/upload_hosts","system","En-têtes HTTP · Publier les paquets des postes","","admin ou edit_host_package","","server.py",1354);
 add("POST","/api/v3/upload_hosts","action","Publier les paquets des postes","","admin ou edit_host_package","","server.py",1354);
 add("HEAD","/upload_host","system","En-têtes HTTP · Publier les paquets des postes","","admin ou edit_host_package","","server.py",1353);
 add("POST","/upload_host","action","Publier les paquets des postes","","admin ou edit_host_package","","server.py",1353);
 add("HEAD","/api/v3/packages_delete","system","En-têtes HTTP · Supprimer des paquets du dépôt","","admin ou edit_host_package ou edit_base_package ou edit_group_package","","server.py",1844,true);
 add("POST","/api/v3/packages_delete","action","Supprimer des paquets du dépôt","Liste de fichiers","admin ou edit_host_package ou edit_base_package ou edit_group_package","","server.py",1844,true);
 add("HEAD","/api/v3/upload_file","system","En-têtes HTTP · Déposer un fichier sur le serveur","","admin","","server.py",1307);
 add("POST","/api/v3/upload_file","action","Déposer un fichier sur le serveur","filename","admin","","server.py",1307);

 section="Logiciels";
 add("GET","/api/v3/normalization_import_softwares","action","Alimenter la table de normalisation depuis l’inventaire","","admin ou view","Enterprise","enterprise.py",49);
 add("POST","/api/v3/normalization_filter","read","Filtrer les libellés de logiciels","filter_string, only_kbs, limit","admin ou view","Enterprise","enterprise.py",81);
 add("POST","/api/v3/normalization_write","action","Enregistrer les correspondances de logiciels","key, original_name, normalized_name, banned, windows_update","admin ou run_report","Enterprise","enterprise.py",120);
 add("GET POST","/api/v3/hosts_for_normalization","read","Retrouver les postes par nom de logiciel","normalizations_original_names, merge, limit","admin ou view","","server.py",3630);
 add("GET","/api/v3/delete_unassigned_softwares","action","Compter ou supprimer les logiciels sans affectation","to_delete (suppression réservée à admin)","admin ou view","","server.py",3722);

 section="Rapports";
 add("GET","/api/v3/reporting_list","read","Lister les rapports enregistrés","","admin ou run_report","Enterprise · Rapports activés","enterprise.py",236);
 add("GET","/api/v3/reporting_exec","report","Exécuter un rapport enregistré","id requis","admin ou run_report","Enterprise · Rapports activés","enterprise.py",147,true);
 add("GET POST","/api/v3/reporting_exec_raw","report","Exécuter une requête de rapport fournie","Champ query du corps JSON","admin ou edit_report","Enterprise · Rapports activés","enterprise.py",190);
 add("GET POST","/api/v3/reporting_save","action","Enregistrer un rapport et sa planification","Corps JSON avec id, name, query, settings, snapshot_name, snapshot_scheduling, snapshot_ttl, as_host_uuid, as_kb_update_id, as_package_uuid, as_software_key","admin ou edit_report","Enterprise · Rapports activés","enterprise.py",252);
 add("GET POST","/api/v3/reporting_delete","action","Supprimer des rapports","Corps JSON contenant une liste d’identifiants","admin ou edit_report","Enterprise · Rapports activés","enterprise.py",306);
 add("POST DELETE","/api/v3/reporting_snapshot","system","Instantanés de rapport · méthode déclarée sans traitement dans cette version","","admin ou run_report","Enterprise · Rapports activés","enterprise.py",332);
 add("GET","/api/v3/reporting_snapshot","action","Créer et enregistrer un instantané de rapport","report_id","admin ou run_report","Enterprise · Rapports activés","enterprise.py",332);

 section="Dépôts secondaires";
 add("GET","/api/v3/get_all_rules","read","Consulter les règles de répartition","","admin ou view","Enterprise","repositories.py",54);
 add("GET","/api/v3/get_all_agentrepos","read","Lister les agents dépôts","pattern","admin ou view","Enterprise","repositories.py",73);
 add("GET","/api/v3/get_sync_version","read","Consulter la version de synchronisation","","admin ou view","Enterprise","repositories.py",101);
 add("GET","/api/v3/get_sync_changelog","read","Lire l’historique de synchronisation","limit","admin ou view","Enterprise","repositories.py",135);
 add("HEAD","/api/v3/save_rules","action","En-têtes HTTP · Enregistrer les règles de répartition","","admin ou edit_repo_rules","Enterprise","repositories.py",154);
 add("POST","/api/v3/save_rules","action","Enregistrer les règles de répartition","","admin ou edit_repo_rules","Enterprise","repositories.py",154);
 add("GET","/api/v3/createupdatefilesync","action","Actualiser les fichiers de synchronisation","","admin ou edit_repo_rules","Enterprise","repositories.py",210);
 add("HEAD","/api/v3/launch_sync_on_remotes_repos","action","En-têtes HTTP · Déclencher la synchronisation de dépôts","","admin ou view","Enterprise · Socket.IO","repositories_socketio.py",32);
 add("GET POST","/api/v3/launch_sync_on_remotes_repos","action","Déclencher la synchronisation de dépôts","uuids, force, audit","admin ou view","Enterprise · Socket.IO","repositories_socketio.py",32);
 add("GET","/api/v3/broadcast_sync_on_remotes_repo","action","Diffuser une demande de synchronisation depuis le serveur","","","Enterprise · Accès local · Socket.IO","repositories_socketio.py",69);

 section="Serveur et distribution";
 add("GET","/ping","read","Consulter la disponibilité et la version du serveur","with_version","","","server.py",1925);
 add("GET","/api/v3/ping","read","Consulter la disponibilité et la version du serveur","with_version","","","server.py",1926,true);
 add("HEAD","/api/v3/global_config","read","En-têtes HTTP · Lire les options globales du serveur","","admin ou view","","server.py",2228);
 add("GET","/api/v3/global_config","read","Lire les options globales du serveur","","admin ou view","","server.py",2228);
 add("GET","/api/v3/waptagent_version","read","Identifier la version publiée de l’agent","","admin ou view","","server.py",2123);
 add("GET","/api/v2/waptagent_version","read","Identifier la version publiée de l’agent","","admin ou view","","server.py",2124,true);
 add("GET","/api/v3/list_configurations","read","Lister les configurations distribuées aux agents","","admin ou register_host","","server.py",4521);
 add("POST","/api/v3/add_configurations","action","Publier des configurations d’agent","set_waptagent","admin","","server.py",4431);
 add("POST","/api/v3/delete_configuration","action","Supprimer une configuration d’agent","hash, name","admin","","server.py",4489);
 add("GET","/api/v3/get_hash_json_content","read","Lire le manifeste des empreintes des binaires","","admin ou view","","server.py",4546);
 add("GET","/api/v3/get_exe_hash","read","Consulter les empreintes des exécutables","","admin","","server.py",4594);
 add("GET","/api/v3/get_agents_info","read","Lister les informations des agents publiés","","admin","","server.py",4685);
 add("POST","/api/v3/upload_agents","action","Déposer un installateur d’agent","agent","admin","","server.py",4712);
 add("POST","/api/v3/delete_agents","action","Supprimer des installateurs d’agent","","admin","","server.py",4748);
 add("HEAD","/api/v3/upload_waptsetup","system","En-têtes HTTP · Publier un installateur WAPT","","admin","","server.py",1469);
 add("POST","/api/v3/upload_waptsetup","action","Publier un installateur WAPT","file, set_default","admin","","server.py",1469);
 add("HEAD","/upload_waptsetup","system","En-têtes HTTP · Publier un installateur WAPT","","admin","","server.py",1470);
 add("POST","/upload_waptsetup","action","Publier un installateur WAPT","file, set_default","admin","","server.py",1470);
 add("GET","/api/v3/get_waptdeploy_exe/<ip>/waptdeploy.exe","system","Obtenir la redirection vers WAPT Deploy","ip dans le chemin","","","server.py",4556);
 add("GET","/api/v3/get_waptagent_exe/<ip>/waptagent.exe","system","Obtenir la redirection vers l’agent WAPT","ip dans le chemin","","","server.py",4561);
 add("GET","/api/v3/import_templates","read","Lire les modèles de messages de l’utilisateur","user","admin","","server.py",4612);
 add("POST","/api/v3/save_templates","action","Enregistrer les modèles de messages","name, user, html_content","admin","","server.py",4648);
 add("POST","/api/v3/delete_templates","action","Supprimer des modèles de messages","name, user","admin","","server.py",4627);
 add("GET","/","system","Accéder à la page d’accueil du serveur","","","","server.py",183);
 add("GET","/homepage_kerberos","system","Accéder à l’accueil avec Kerberos","","","","server.py",184);
 add("GET","/lang/<language>","system","Changer la langue de la session","language dans le chemin","","","server.py",177);

 section="Accès et licences";
 add("HEAD","/api/v3/login","system","En-têtes HTTP · Ouvrir une session","","","","server.py",1581);
 add("POST GET","/api/v3/login","system","Ouvrir une session","","","","server.py",1581);
 add("HEAD","/login","system","En-têtes HTTP · Ouvrir une session","","","","server.py",1583);
 add("POST GET","/login","system","Ouvrir une session","","","","server.py",1583);
 add("HEAD","/api/v3/login_kerberos","system","En-têtes HTTP · Ouvrir une session avec Kerberos","","","","server.py",1582);
 add("POST GET","/api/v3/login_kerberos","system","Ouvrir une session avec Kerberos","","","","server.py",1582);
 add("POST","/api/v3/login_self_service","system","Ouvrir une session libre-service","","","","server.py",1747);
 add("POST","/login_self_service","system","Ouvrir une session libre-service","","","","server.py",1748);
 add("HEAD","/api/v3/logout","system","En-têtes HTTP · Fermer la session","","","","server.py",1736);
 add("POST GET","/api/v3/logout","system","Fermer la session","","","","server.py",1736);
 add("HEAD","/api/v3/get_temp_client_cert","system","En-têtes HTTP · Demander un certificat client temporaire","","Authentification requise","","server.py",1554);
 add("POST","/api/v3/get_temp_client_cert","system","Demander un certificat client temporaire","client_csr","Authentification requise","","server.py",1554);
 add("GET","/api/v3/user_infos","read","Consulter les informations de la session","","","","server.py",4186);
 add("GET","/api/v3/get_current_user_acls","read","Lire les droits de l’utilisateur courant","","admin ou view","","server.py",2181);
 add("GET","/api/v3/users_acls","read","Lister les comptes et leurs droits","","admin","","server.py",2198);
 add("HEAD","/api/v3/users_acls","system","En-têtes HTTP · Lister les comptes et leurs droits","","admin","","server.py",2198);
 add("POST DELETE","/api/v3/users_acls","action","Modifier les comptes et leurs droits","","admin","","server.py",2262);
 add("HEAD","/api/v3/change_password","action","En-têtes HTTP · Changer le mot de passe administrateur","","admin","","server.py",1521,true);
 add("POST","/api/v3/change_password","action","Changer le mot de passe administrateur","","admin","","server.py",1521,true);
 add("POST","/api/v3/set_user_password","action","Définir un mot de passe utilisateur","","admin ou view","","server.py",4201);
 add("POST","/api/v3/invalidate_user_password","action","Invalider un mot de passe utilisateur","","admin ou view","","server.py",4236);
 add("POST","/api/v3/clear_account_otp","action","Réinitialiser le second facteur d’un compte","","admin","","server.py",2343);
 add("POST","/api/v3/set_account_otp","action","Configurer le second facteur d’un compte","","Authentification requise","","server.py",2386);
 add("GET","/api/v3/get_auth_logs","read","Lire le journal des authentifications","pattern, limit, columns, order, descending, authenticated, forbidden","admin","","server.py",4269);
 add("GET","/api/v3/clear_auth_logs","action","Effacer le journal des authentifications","","admin","","server.py",4316);
 add("GET","/api/v3/known_signers_certificates","read","Consulter les certificats des signataires connus","","admin ou view","","server.py",3915);
 add("POST","/api/v3/trusted_signers_certificates","action","Ajouter des certificats de confiance","","admin","","server.py",3834);
 add("DELETE","/api/v3/trusted_signers_certificates","action","Retirer des certificats de confiance","fingerprints","admin","","server.py",3834);
 add("GET","/api/v3/trusted_signers_certificates","read","Lister les certificats des signataires approuvés","","admin","","server.py",3834);
 add("POST","/api/v3/licences","action","Ajouter des licences","","admin","","server.py",4329);
 add("DELETE","/api/v3/licences","action","Retirer des licences","licences_nr","admin","","server.py",4329);
 add("GET","/api/v3/licences","read","Consulter les licences","","admin","","server.py",4329);

 section="WADS";
 add("GET","/api/v3/get_iso_config","read","Consulter les configurations ISO","","admin ou wads_view ou wads_host_deploy ou wads_admin","Enterprise · WADS activé","wads.py",47);
 add("POST","/api/v3/save_iso_config","action","Enregistrer les configurations ISO","","admin ou wads_admin","Enterprise · WADS activé","wads.py",1157);
 add("GET POST","/api/v3/delete_iso_config","action","Supprimer des configurations ISO","","admin","Enterprise · WADS activé","wads.py",114);
 add("POST","/api/v3/delete_iso","action","Supprimer des images ISO","","admin","WADS activé","wads.py",83);
 add("GET","/api/v3/get_deploy_config","read","Lister les configurations de déploiement","","admin ou wads_view ou wads_host_deploy ou wads_admin","Enterprise · WADS activé","wads.py",137);
 add("POST","/api/v3/save_deploy_config","action","Enregistrer des configurations de déploiement","","admin ou wads_admin","Enterprise · WADS activé","wads.py",152);
 add("GET POST","/api/v3/delete_deploy_config","action","Supprimer des configurations de déploiement","","admin ou wads_admin","Enterprise · WADS activé","wads.py",169);
 add("GET","/api/v3/get_driver_bundle_names","read","Lister les lots de pilotes","","admin ou wads_view ou wads_host_deploy ou wads_admin","Enterprise · WADS activé","wads.py",192);
 add("GET","/api/v3/get_driver_filehashes","read","Lire les empreintes des fichiers de pilotes","","admin ou wads_view ou wads_host_deploy ou wads_admin","WADS activé","wads.py",390);
 add("POST","/api/v3/upload_deploy_files","action","Charger les fichiers de déploiement","filename, folder, hash, check_need_upload, overwrite","admin ou wads_admin","WADS activé","wads.py",222);
 add("POST","/api/v3/delete_driver_bundles","action","Supprimer des lots de pilotes","","admin ou wads_admin","WADS activé","wads.py",315);
 add("DELETE","/api/v3/delete_unused_driver_files","action","Nettoyer les fichiers de pilotes inutilisés","","admin ou wads_admin","WADS activé","wads.py",344,true);
 add("GET POST","/api/v3/get_host_deploy","read","Chercher les postes préparés pour WADS","search, limit","admin ou wads_admin ou wads_host_deploy ou wads_view","Enterprise","wads.py",407);
 add("POST","/api/v3/save_host_deploy","action","Enregistrer les affectations WADS","","admin ou wads_host_deploy ou wads_admin","Enterprise · WADS activé","wads.py",447);
 add("GET POST","/api/v3/delete_host_deploy","action","Retirer des affectations WADS","","admin ou wads_host_deploy ou wads_admin","Enterprise","wads.py",464);
 add("POST","/api/v3/import_host_from_inventory","action","Importer des postes depuis le parc WAPT","uuids","admin ou wads_host_deploy ou wads_admin","Enterprise · WADS activé","wads.py",488);
 add("GET","/api/v3/import_host_from_inventory","action","Importer des postes depuis le parc WAPT","","admin ou wads_host_deploy ou wads_admin","Enterprise · WADS activé","wads.py",488);
 add("POST","/api/v3/import_host_from_json","action","Importer des postes depuis des données JSON","hostname, uuid, mac_addresses, ip_address, manufacturer, product, serial_number, deploy_config_name","admin ou wads_host_deploy ou wads_admin","Enterprise · WADS activé","wads.py",582);
 add("POST","/api/v3/upload_winpe","action","Publier un environnement WinPE","filename, arch","admin ou wads_admin","WADS activé","wads.py",666);
 add("GET","/api/v3/check_winpe_exist","read","Vérifier la présence de WinPE","","admin ou view ou wads_view ou wads_host_deploy ou wads_admin","WADS activé","wads.py",736);
 add("GET","/api/v3/get_winpe_version","read","Identifier la version de WinPE","","","WADS activé","wads.py",1146);
 add("GET","/api/v3/get_diskpart_script","read","Lister les scripts de partitionnement","","admin ou wads_view ou wads_host_deploy ou wads_admin","Enterprise · WADS activé","wads.py",747);
 add("POST","/api/v3/save_diskpart_script","action","Enregistrer des scripts de partitionnement","","admin ou wads_admin","Enterprise · WADS activé","wads.py",763);
 add("GET POST","/api/v3/delete_diskpart_script","action","Supprimer des scripts de partitionnement","","admin ou wads_admin","Enterprise · WADS activé","wads.py",784);
 add("POST","/2PXE/Boot","system","Préparer le démarrage réseau 2PXE","ignore_ipxescript, keymap, uefi","","","wads.py",807);
 add("GET POST","/api/v3/baseipxe","system","Obtenir le script de démarrage iPXE","ignore_ipxescript, keymap, uefi","","","wads.py",808);
 add("GET","/api/v3/get_host_ipxe","system","Obtenir le script iPXE du poste","ip_address, mac_address, asset, manufacturer, product, serial_number, uefi, ignore_ipxescript, already_pass","","WADS activé","wads.py",824);
 add("GET POST","/api/v3/get_wads_config","action","Récupérer la configuration et modifier selon le mode l’attente de déploiement","mac_address, ip_address, conf_only","","WADS activé","wads.py",955);
 add("GET POST","/api/v3/wads_register_host","action","Enregistrer un poste depuis WADS","uuid, hostname, mac_address, ip_address, manufacturer, product, asset, serial_number","","WADS activé","wads.py",1041);
 add("POST","/api/v3/set_host_wads_status","action","Transmettre l’état du déploiement","host_status, mac_address","","WADS activé","wads.py",1115);
 add("GET","/api/v3/get_wads_exe/<ip>/wads.exe","system","Obtenir la redirection vers WADS","ip dans le chemin","","WADS activé","wads.py",1128);
 add("GET","/api/v3/get_wads_exe/<ip>/wads32.exe","system","Obtenir la redirection vers WADS 32 bits","ip dans le chemin","","WADS activé","wads.py",1134);
 add("GET","/api/v3/get_wads_exe/<ip>/wads64.exe","system","Obtenir la redirection vers WADS 64 bits","ip dans le chemin","","WADS activé","wads.py",1140);

 section="Windows Update";
 add("GET","/api/v2/wsusscan2_status","read","Vérifier le catalogue hors ligne de Windows Update","","admin ou view","Enterprise · WAPT WUA activé","wsus.py",124);
 add("GET","/api/v3/download_wsusscan","action","Télécharger le catalogue de détection","force","admin ou edit_wsus_package","Enterprise · WAPT WUA activé","wsus.py",66);
 add("GET","/api/v3/download_missing_cabs","action","Récupérer les fichiers CAB manquants","","admin ou edit_wsus_package","Enterprise · WAPT WUA activé","wsus.py",90);
 add("GET","/api/v3/show_download_missing_cabs","read","Lister les fichiers CAB manquants","","admin ou edit_wsus_package","Enterprise · WAPT WUA activé","wsus.py",98);
 add("DELETE","/api/v3/wsus_downloads","action","Supprimer des tâches de téléchargement","ids","admin ou edit_wsus_package","Enterprise · WAPT WUA activé","wsus.py",170);
 add("GET POST","/api/v3/wsus_downloads","read","Consulter les téléchargements de mises à jour","ids, kind, skipped, status, limit","admin ou edit_wsus_package","Enterprise · WAPT WUA activé","wsus.py",170);
 add("POST","/api/v3/wsus_downloads_delete","action","Supprimer des tâches de téléchargement","Liste d’identifiants","admin ou edit_wsus_package","Enterprise · WAPT WUA activé","wsus.py",230);
 add("GET","/api/v3/windows_products","read","Lister les produits Windows","","admin ou view","Enterprise · WAPT WUA activé","wsus.py",254);
 add("GET","/api/v3/windows_updates_classifications","read","Lister les catégories de mises à jour","","admin ou view","Enterprise · WAPT WUA activé","wsus.py",264);
 add("GET","/api/v3/windows_updates","read","Filtrer les mises à jour du catalogue","classifications, products","admin ou view","Enterprise · WAPT WUA activé","wsus.py",274);
 add("POST","/api/v3/windows_updates_delete","action","Supprimer des mises à jour du catalogue","","admin ou edit_wsus_package","Enterprise · WAPT WUA activé","wsus.py",302);
 add("POST","/api/v3/windows_updates_files_delete","action","Supprimer des fichiers de mises à jour","","admin ou edit_wsus_package","Enterprise · WAPT WUA activé","wsus.py",326);
 add("GET","/api/v3/hosts_for_windows_update","read","Consulter les associations de mises à jour","update_id (comparé au champ host dans cette version)","admin ou view","Enterprise · WAPT WUA activé","wsus.py",360);
 add("GET POST","/api/v3/hosts_for_wua","read","Retrouver les postes par mises à jour WUA","wua_uuids, merge, limit","admin ou view","","server.py",3543);
 add("GET POST","/api/v3/download_windows_update","action","Programmer le téléchargement de mises à jour","update_ids, force","admin ou edit_wsus_package","Enterprise · WAPT WUA activé","wsus.py",381);
 add("GET","/api/v3/cancel_download_tasks","action","Annuler des téléchargements","task_ids","admin ou edit_wsus_package","Enterprise · WAPT WUA activé","wsus.py",432);
 add("GET","/api/v3/trigger_delete_non_assigned_kb","action","Nettoyer les correctifs non affectés","delete_files, delete_records","admin ou edit_wsus_package","Enterprise · WAPT WUA activé","wsus.py",452);
 add("GET","/api/v3/get_storage_used_by_kbs","read","Mesurer l’espace occupé par les correctifs","","admin ou edit_wsus_package ou view","Enterprise · WAPT WUA activé","wsus.py",463);
 add("POST","/api/v3/upload_windows_updates","action","Déposer des fichiers de mise à jour","filename, hash, check_need_upload, overwrite","admin ou edit_wsus_package","Enterprise · WAPT WUA activé","wsus.py",482);
 add("HEAD","/api/v3/trigger_waptwua_scan","action","En-têtes HTTP · Lancer une analyse WUA sur un agent","","admin ou view","Enterprise · Socket.IO","wsus_socketio.py",21);
 add("GET POST","/api/v3/trigger_waptwua_scan","action","Lancer une analyse WUA sur un agent","","admin ou view","Enterprise · Socket.IO","wsus_socketio.py",21);
 add("HEAD","/api/v3/trigger_waptwua_download","action","En-têtes HTTP · Lancer le téléchargement WUA sur un agent","","admin ou view","Enterprise · Socket.IO","wsus_socketio.py",29);
 add("GET POST","/api/v3/trigger_waptwua_download","action","Lancer le téléchargement WUA sur un agent","","admin ou view","Enterprise · Socket.IO","wsus_socketio.py",29);
 add("HEAD","/api/v3/trigger_waptwua_install","action","En-têtes HTTP · Lancer l’installation WUA sur un agent","","admin ou view","Enterprise · Socket.IO","wsus_socketio.py",37);
 add("GET POST","/api/v3/trigger_waptwua_install","action","Lancer l’installation WUA sur un agent","","admin ou view","Enterprise · Socket.IO","wsus_socketio.py",37);

 const shared=entries.length,later={version:'2.7',build:'2.7.0.19718',
  source:'https://wapt.tranquil.it/wapt/releases/wapt-2.7.0.19718-49874e91/',documentation:''};
 section="Parc";
 add("POST","/api/v3/host_data","read","Lire un champ ou un inventaire du poste","Les paramètres de la forme GET, en JSON","admin ou view","","server.py",3612);
 add("POST","/api/v1/host_data","read","Lire un champ ou un inventaire du poste","Les paramètres de la forme GET, en JSON","admin ou view","","server.py",3613);
 add("POST","/api/v3/add_asset","action","Déclarer un équipement","Fiche JSON, comme un inventaire d’agent","admin ou add_asset","","server.py",414);
 section="Paquets";
 add("HEAD","/api/v3/packages_delete_by_uuid","system","En-têtes HTTP · Supprimer des paquets du dépôt par identifiant","","admin ou edit_host_package ou edit_base_package ou edit_group_package","","server.py",1953);
 add("POST","/api/v3/packages_delete_by_uuid","action","Supprimer des paquets du dépôt par identifiant","Liste d’identifiants de paquets","admin ou edit_host_package ou edit_base_package ou edit_group_package","","server.py",1953);
 add("POST","/api/v3/dag_download_files","action","Demander des téléchargements par dossier d’échange","Liste de téléchargements","admin ou view","Dossiers d’échange configurés sur le serveur","server.py",4668);
 section="Accès et licences";
 add("HEAD","/api/v3/oauth2_params","system","En-têtes HTTP · Lire les paramètres de connexion OpenID","","","","server.py",1651);
 add("GET POST","/api/v3/oauth2_params","read","Lire les paramètres de connexion OpenID","","","OpenID configuré","server.py",1651);
 add("GET","/api/v3/check_user_exists","read","Vérifier qu’un compte ou un rôle existe","name requis","admin ou manage_accounts","","server.py",2319);
 add("GET","/api/v3/get_user_acls","read","Lire les droits d’un compte · directs, par rôle et résultants","username requis","admin ou manage_accounts","","server.py",2339);
 add("POST","/api/v3/get_users_resulting_acls","read","Lire les droits résultants de plusieurs comptes","names","admin ou manage_accounts","","server.py",2400);
 add("POST","/api/v3/get_auth_logs","read","Lire le journal des authentifications","Les paramètres de la forme GET, en JSON","admin","","server.py",4747);
 add("POST","/api/v3/set_account_certificate","action","Associer un certificat à son propre compte","","Authentification requise","","server.py",5382);
 for(const e of entries.slice(shared))Object.assign(e,later);

 // Droits déclarés qui changent avec la 2.7. Les autres sont identiques.
 const rights={'GET /api/v3/reporting_exec':'admin ou run_report ou edit_report',
  'GET /api/v3/known_signers_certificates':'admin ou view ou manage_accounts',
  'HEAD /api/v3/global_config':'Authentification requise','GET /api/v3/global_config':'Authentification requise'};
 for(const id of ['HEAD /api/v3/users_acls','GET /api/v3/users_acls','POST /api/v3/users_acls','DELETE /api/v3/users_acls',
  'POST /api/v3/clear_account_otp','GET /api/v3/trusted_signers_certificates','POST /api/v3/trusted_signers_certificates',
  'DELETE /api/v3/trusted_signers_certificates'])rights[id]='admin ou manage_accounts';
 const gone=new Set(['GET /api/v3/reporting_exec_raw','POST /2PXE/Boot']);
 // Constaté dans les sources, pas sur un serveur.
 const notes={'GET /api/v3/hosts_for_package':'Avec la 2.7.0.19718, la forme GET échoue côté serveur. WAPTEXT passe alors par POST.'};
 window.wxApiCatalog=Object.freeze(entries.map((e,i)=>{
  const id=e.method+' '+e.path;
  return Object.freeze({...e,versions:Object.freeze(i>=shared?['2.7']:gone.has(id)?['2.6.1']:['2.6.1','2.7']),
   laterRights:i<shared&&rights[id]||'',note:notes[id]||''})
 }));
})();
