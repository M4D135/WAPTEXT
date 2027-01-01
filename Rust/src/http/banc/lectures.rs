//! Lectures servies. Chaque fonction garde la forme et les limites du serveur :
//! colonnes inconnues ignorées, limite par défaut, erreurs sans résultat.
use super::{parc::date, *};
use base64::{engine::general_purpose::STANDARD, Engine};

/// Colonnes ajoutées quand la demande n’écarte pas les colonnes habituelles.
const HABITUELLES: &str = "uuid,host_status,computer_fqdn,description,last_seen_on,server_uuid";

pub(super) fn texte(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Array(l) => l.iter().map(texte).collect::<Vec<_>>().join(","),
        v => v.to_string(),
    }
}
/// Une expression simple : des morceaux séparés par `|`, sans tenir compte de la casse.
fn contient(texte: &str, motif: &str) -> bool {
    let texte = texte.to_lowercase();
    let mut morceaux = motif.split('|').map(|m| m.trim_matches(['^', '$', '.', '*']).to_lowercase());
    morceaux.any(|m| texte.contains(&m))
}
fn entier(s: &str) -> bool {
    s.trim().parse::<i64>().is_ok_and(|n| n != 0)
}

pub(super) fn ping(e: &mut Etat, d: &Demande) -> Reponse {
    let mut r = json!({"uuid":"00000000-0000-4000-9000-000000000001","date":date(crate::clock::utc())});
    // La version n’est dite qu’à une session ouverte.
    if !d.compte.is_empty() {
        r["version"] = json!(e.version);
        r["full_version"] = json!(if e.recente() { "2.7.0.19718" } else { "2.6.1.17765" });
    }
    Reponse::ok(r)
}

/// Valeur d’une colonne. `None` pour une colonne que le serveur ne connaît pas.
fn colonne(p: &Poste, nom: &str) -> Option<Value> {
    if let Some((racine, suite)) = nom.split_once('/') {
        let sous = p.fiche.get(racine)?;
        return Some(sous.pointer(&format!("/{suite}")).cloned().unwrap_or(Value::Null));
    }
    if let Some(code) = nom.strip_prefix("software_version#") {
        let nom = STANDARD.decode(code).ok().and_then(|o| String::from_utf8(o).ok())?;
        let vus = p.logiciels.iter().filter(|l| texte(&l["normalized_name"]) == nom);
        return Some(vus.map(|l| format!(" {}", texte(&l["version"]))).collect());
    }
    match nom {
        "reachable" => Some(json!(if p.connecte { "OK" } else { "DISCONNECTED" })),
        "listening_address" => Some(json!(p.connecte.then(|| format!("sid-{}", p.nom())))),
        "listening_timestamp" => Some(if p.connecte { p.fiche["last_seen_on"].clone() } else { Value::Null }),
        "listening_protocol" => Some(json!(p.connecte.then_some("websockets"))),
        "main_ip" => Some(p.fiche["host_networking"]["main_ip"][0].clone()),
        "remote_reboot_allowed" | "remote_shutdown_allowed" => Some(p.fiche["wapt_status"][nom].clone()),
        nom => p.fiche.get(nom).cloned(),
    }
}
fn retenu(p: &Poste, d: &Demande) -> bool {
    let parmi = |champ: &str, v: &str| d.champ(champ).is_none_or(|s| s.split("||").any(|x| x == v));
    let uuids = d.liste("uuid");
    let filtre = |champ: &str| {
        let brut = d.champ(champ)?;
        let (champs, motif) = brut.split_once(':')?;
        let (inverse, motif) = match motif.strip_prefix("not ").or_else(|| motif.strip_prefix('!')) {
            Some(m) => (true, m),
            None => (false, motif),
        };
        let vu = champs.split(',').any(|c| match c.trim() {
            "installed_packages" => p.paquets.iter().any(|x| contient(&texte(&x["package"]), motif)),
            "installed_softwares" => p.logiciels.iter().any(|x| contient(&texte(&x["name"]), motif)),
            c => colonne(p, c).is_some_and(|v| contient(&texte(&v), motif)),
        });
        Some(vu != inverse)
    };
    let etat = texte(&p.fiche["host_status"]);
    let unite = texte(&p.fiche["computer_ad_ou"]);
    let sous = d.champ("include_childs_ou").is_some_and(|v| entier(&v) || v == "true");
    let unites = d.champ("organizational_unit").is_none_or(|s| {
        s.split("||").any(|x| unite == x || (sous && unite.ends_with(&format!(",{x}"))))
    });
    let groupes = d.liste("groups");
    (uuids.is_empty() || uuids.iter().any(|u| u == p.uuid()))
        && filtre("filter").unwrap_or(true)
        && !filtre("not_filter").unwrap_or(false)
        && (!d.oui("has_errors") || etat == "ERROR")
        && (!d.oui("need_upgrade") || matches!(etat.as_str(), "ERROR" | "TO-UPGRADE"))
        && (!d.oui("reachable") || p.connecte)
        && parmi("ad_site", &texte(&p.fiche["computer_ad_site"]))
        && parmi("platform", &texte(&p.fiche["platform"]))
        && unites
        && (groupes.is_empty() || groupes.iter().any(|g| p.paquet(g).is_some()))
}
pub(super) fn postes(e: &mut Etat, d: &Demande) -> Reponse {
    let mut colonnes = if d.oui("no_default_columns") { "uuid" } else { HABITUELLES }
        .split(',')
        .map(str::to_owned)
        .collect::<Vec<_>>();
    for c in d.liste("columns") {
        if !colonnes.contains(&c) {
            colonnes.push(c);
        }
    }
    let inscrits = |p: &&Poste| !p.fiche["server_uuid"].is_null() && d.acces.voit(p) && retenu(p, d);
    let mut vus = e.postes.iter().filter(inscrits).collect::<Vec<_>>();
    // Du plus récent au plus ancien, sauf demande contraire.
    let ordre = d.champ("order_by").filter(|c| e.postes.first().is_some_and(|p| p.fiche.get(c).is_some()));
    let montant = ordre.is_some() && d.nombre("order_direction") == Some(0);
    let ordre = ordre.unwrap_or_else(|| "last_seen_on".into());
    vus.sort_by_cached_key(|p| texte(&p.fiche[&ordre]));
    if !montant {
        vus.reverse();
    }
    let lignes = vus
        .into_iter()
        .take(d.nombre("limit").unwrap_or(1000))
        .map(|p| colonnes.iter().filter_map(|c| Some((c.clone(), colonne(p, c)?))).collect())
        .collect::<Vec<Value>>();
    let msg = format!("{} hosts returned", lignes.len());
    Reponse::dire(json!(lignes), &msg)
}

/// Ne garder que les colonnes demandées, dans une ligne qui les connaît.
fn projeter(ligne: &Value, colonnes: &[String], toujours: &str) -> Value {
    if colonnes.is_empty() {
        return ligne.clone();
    }
    let gardees = colonnes.iter().map(String::as_str).chain([toujours]);
    gardees.filter_map(|c| Some((c.to_owned(), ligne.get(c)?.clone()))).collect()
}
pub(super) fn donnees(e: &mut Etat, d: &Demande) -> Reponse {
    let (uuids, champ) = (d.liste("uuid"), d.champ("field").unwrap_or_default());
    if uuids.is_empty() || champ.is_empty() {
        return Reponse::exception("ewaptmissingparameter", "uuid and field are required");
    }
    let vus = e.postes.iter().filter(|p| uuids.iter().any(|u| u == p.uuid()) && d.acces.voit(p));
    let vus = vus.collect::<Vec<_>>();
    if vus.is_empty() {
        return Reponse::exception("ewaptunknownhost", "No host allowed for this user");
    }
    let colonnes = d.liste("columns");
    let limite = d.nombre("limit").unwrap_or(usize::MAX);
    let lignes = |liste: fn(&Poste) -> &Vec<Value>, cle: &str| {
        let toutes = vus.iter().flat_map(|p| liste(p)).take(limite);
        toutes.map(|l| projeter(l, &colonnes, cle)).collect::<Vec<_>>()
    };
    let resultat = match champ.as_str() {
        "installed_packages" => json!(lignes(|p| &p.paquets, "host")),
        "installed_softwares" => json!(lignes(|p| &p.logiciels, "host")),
        "wsusupdates" => json!(lignes(|p| &p.correctifs, "host")),
        "audit_data" => json!(lignes(|p| &p.audits, "host_id")),
        champ if vus[0].fiche.get(champ).is_some() => {
            let ligne = |p: &&Poste| json!({"uuid":p.uuid(),(champ):p.fiche[champ]});
            json!(vus.iter().map(ligne).collect::<Vec<_>>())
        }
        _ => return Reponse::exception("exception", "Unknown field"),
    };
    Reponse::dire(resultat, "host data returned")
}
/// Postes d’un paquet. En 2.7, le GET échoue toujours et seul le POST répond.
pub(super) fn installations(e: &mut Etat, d: &Demande) -> Reponse {
    if e.recente() && d.methode == "GET" {
        return Reponse::json(500, json!({"success":false,"msg":"Internal Server Error"}));
    }
    let paquets = d.liste("package");
    let colonnes = d.liste("columns");
    let mut lignes = vec![];
    for p in e.postes.iter().filter(|p| d.acces.voit(p)) {
        for pose in p.paquets.iter().filter(|x| paquets.iter().any(|n| x["package"] == **n)) {
            let mut ligne = projeter(pose, &colonnes, "host");
            for champ in ["computer_name", "computer_fqdn", "host_status", "last_seen_on"] {
                ligne[format!("host_{champ}")] = p.fiche[champ].clone();
            }
            lignes.push(ligne);
        }
    }
    lignes.truncate(d.nombre("limit").unwrap_or(1000));
    Reponse::ok(json!(lignes))
}
/// Paquets posés, regroupés par version, section, état et audit. Ni date ni journal.
pub(super) fn poses(e: &mut Etat, d: &Demande) -> Reponse {
    const CLES: [&str; 5] = ["package", "version", "section", "install_status", "last_audit_status"];
    let (uuids, voulus) = (d.liste("host_uuids"), d.liste("install_status"));
    let mut lignes: Vec<Value> = vec![];
    for p in e.postes.iter().filter(|p| uuids.iter().any(|u| u == p.uuid()) && d.acces.voit(p)) {
        for pose in p.paquets.iter().filter(|x| voulus.is_empty() || voulus.iter().any(|s| x["install_status"] == **s)) {
            match lignes.iter_mut().find(|l| CLES.iter().all(|k| l[k] == pose[k])) {
                Some(l) => l["host_uuids"].as_array_mut().expect("postes").push(json!(p.uuid())),
                None => {
                    let mut ligne = json!({"host_uuids":[p.uuid()]});
                    for cle in CLES {
                        ligne[cle] = pose[cle].clone();
                    }
                    lignes.push(ligne);
                }
            }
        }
    }
    lignes.truncate(d.nombre("limit").unwrap_or(1000));
    Reponse::ok(json!(lignes))
}
/// Certificats de confiance du serveur : un seul atelier est approuvé.
pub(super) fn approuves(_: &mut Etat, _: &Demande) -> Reponse {
    let atelier = json!({"cn":"Atelier fictif","fingerprint":"ab".repeat(32),"fingerprint_sha1":"ab".repeat(20)});
    Reponse::ok(json!({"trusted":[atelier],"certificates":[]}))
}
/// File de l’agent, relayée en direct : un poste sans liaison ne répond pas.
pub(super) fn file(e: &mut Etat, d: &Demande) -> Reponse {
    let uuid = d.liste("uuid").into_iter().next().unwrap_or_default();
    match e.postes.iter().find(|p| p.uuid() == uuid && d.acces.voit(p)) {
        Some(p) if p.connecte => Reponse::dire(p.file.json(), &format!("Tasks status for {uuid}")),
        _ => Reponse::exception("ewapthostunreachable", "Host not connected, Websocket sid not in database"),
    }
}
pub(super) fn depot(e: &mut Etat, d: &Demande) -> Reponse {
    let sections = d.champ("sections").unwrap_or_else(|| "base,wsus".into());
    let recherche = d.champ("q").unwrap_or_default();
    let retenu = |p: &&Value| {
        let dans = ["package", "name", "description"].iter().any(|k| contient(&texte(&p[*k]), &recherche));
        sections.split(',').any(|s| p["section"] == s) && dans
    };
    let mut lignes = e.depot.iter().filter(retenu).cloned().collect::<Vec<_>>();
    // Par défaut, une seule version par nom, architecture et maturité.
    if d.champ("newest_only").is_none_or(|v| entier(&v)) {
        let genre = |p: &Value| ["package", "architecture", "maturity", "locale"].map(|k| texte(&p[k]));
        let toutes = lignes.clone();
        lignes.retain(|p| {
            let freres = toutes.iter().filter(|x| genre(x) == genre(p));
            parc::recente(freres).is_some_and(|m| m["version"] == p["version"])
        });
    }
    Reponse::ok(json!(lignes))
}
pub(super) fn agent(e: &mut Etat, _: &Demande) -> Reponse {
    let version = if e.recente() { "2.7.0.19718" } else { "2.6.1.17765" };
    Reponse::ok(json!({"waptagent_version":version,"waptagent_sha256":"0".repeat(64),
        "waptagent_timestamp":"2026-11-02T09:00:00","waptsetup_version":version,
        "waptsetup_timestamp":"2026-11-02T09:00:00"}))
}
fn distincts(e: &Etat, d: &Demande, champ: &str) -> Reponse {
    let vus = e.postes.iter().filter(|p| d.acces.voit(p)).map(|p| texte(&p.fiche[champ]));
    let mut liste = vus.filter(|s| !s.is_empty()).collect::<Vec<_>>();
    liste.sort();
    liste.dedup();
    Reponse::ok(json!(liste))
}
pub(super) fn sites(e: &mut Etat, d: &Demande) -> Reponse {
    distincts(e, d, "computer_ad_site")
}
pub(super) fn unites(e: &mut Etat, d: &Demande) -> Reponse {
    distincts(e, d, "computer_ad_ou")
}
pub(super) fn reglages(_: &mut Etat, _: &Demande) -> Reponse {
    Reponse::ok(json!({"server_uuid":"00000000-0000-4000-9000-000000000001","use_kerberos":true,
        "waptwua_enable":true,"wads_enable":true,"reporting_enable":true,"repo_rules_enable":false,
        "repo_sync_enable":false,"require_totp_for_admin":false,"cspn_toe":false}))
}
/// Licences au format relevé dans la 2.7. Le numéro et le contact ne doivent jamais s’afficher.
pub(super) fn licences(_: &mut Etat, _: &Demande) -> Reponse {
    let jour = |n: i64| date(crate::clock::utc() + time::Duration::days(n))[..10].to_owned();
    let ligne = |produit: &str, nombre: u64, fin: i64, serveur: &str| {
        json!({"product":produit,"licenced_to":"Société fictive","licence_nr":"NUMERO-FICTIF","count":nombre,
            "valid_from":jour(-300),"valid_until":jour(fin),"server_uuid":serveur,"contact_email":"contact@exemple.invalid"})
    };
    Reponse::ok(json!([ligne("WAPT Enterprise", 100, 200, "00000000-0000-4000-9000-000000000001"),
        ligne("WAPT Enterprise", 20, 30, "")]))
}
pub(super) fn journal(_: &mut Etat, d: &Demande) -> Reponse {
    // Une colonne que la console n’a pas à lire trahirait une demande trop large.
    assert_eq!(d.liste("columns"), ["created_on", "user", "authenticated"]);
    let quand = |h: i64| date(crate::clock::utc() - time::Duration::hours(h))[..19].to_owned();
    Reponse::ok(json!([(1, "lecteur"), (2, "lecteur"), (3, "inconnu"), (40, "ancien")].map(|(h, nom)| {
        json!({"created_on":quand(h),"user":nom,"authenticated":false})
    })))
}
pub(super) fn synchro(_: &mut Etat, _: &Demande) -> Reponse {
    Reponse::ok(json!({"version":14,"id":1,"progression":null,"sync_in_progress":false}))
}
pub(super) fn catalogue(_: &mut Etat, _: &Demande) -> Reponse {
    let quand = (crate::clock::utc() - time::Duration::days(2)).unix_timestamp();
    Reponse::ok(json!({"wsus_timestamp":quand,"wsus_size":734_003_200u64}))
}
pub(super) fn cabs(_: &mut Etat, _: &Demande) -> Reponse {
    Reponse::ok(json!(["https://exemple.invalid/a.cab", "https://exemple.invalid/b.cab"]))
}
pub(super) fn droits(e: &mut Etat, _: &Demande) -> Reponse {
    if !e.recente() {
        return Reponse::ok(json!(e.droits));
    }
    // La 2.7 nomme autrement les mêmes comptes et y ajoute les rôles.
    let lignes = e.droits.iter().map(|r| {
        json!({"id":r["id"],"name":r["username"],"acls":r["acls"],"auth_method":"passwd","managed_by":null,
            "is_role":false,"roles":comptes::roles(texte(&r["username"]).as_str()),"description":null,"created_on":r["created_on"],"created_by":r["created_by"],
            "updated_on":r["updated_on"],"updated_by":r["updated_by"],"expiration_date":r["expiration_date"],
            "last_login_timestamp":null,"user_certificate":null,"user_fingerprint":null,"user_fingerprint_sha1":null,
            "signature":null,"signer":null,"_has_otp":r["_has_otp"],"_is_local_user":true})
    });
    let mut lignes = lignes.collect::<Vec<_>>();
    lignes.extend(comptes::definitions());
    Reponse::ok(json!(lignes))
}
/// Droits de la session, recalculés par le serveur à chaque demande.
pub(super) fn mes_droits(e: &mut Etat, d: &Demande) -> Reponse {
    let compte = e.comptes.iter().find(|c| c.nom == d.compte);
    Reponse::ok(compte.map_or(json!({}), |c| c.droits.clone()))
}
pub(super) fn diffusions(e: &mut Etat, d: &Demande) -> Reponse {
    let uuids = d.liste("uuids");
    let mut resultat = json!({});
    for p in e.postes.iter().filter(|p| uuids.iter().any(|u| u == p.uuid()) && d.acces.voit(p)) {
        for carte in p.fiche["host_networking"]["interfaces"].as_array().into_iter().flatten() {
            let (mac, diffusion) = (&carte["mac"], texte(&carte["addr"][0]["broadcast"]));
            if resultat[&diffusion].is_null() {
                resultat[&diffusion] = json!([]);
            }
            resultat[&diffusion].as_array_mut().expect("adresses").push(mac.clone());
        }
    }
    Reponse::dire(resultat, &format!("Broadcast address and mac address list for {} hosts", uuids.len()))
}

/// Relais de réveil en liaison. Le serveur les rend tous, sans borner au périmètre du compte.
pub(super) fn relais(e: &mut Etat, _: &Demande) -> Reponse {
    let relais = e.postes.iter().filter(|p| p.connecte && p.fiche["wapt_status"]["wol_relay"] == true);
    let lignes = relais.map(|p| {
        json!({"uuid":p.uuid(),"server_uuid":p.fiche["server_uuid"],"host_info":p.fiche["host_info"]})
    });
    let lignes = lignes.collect::<Vec<_>>();
    let msg = format!("{} connected wake-on-lan relays", lignes.len());
    Reponse::dire(json!(lignes), &msg)
}

type Calcul = fn(&Etat) -> Vec<Value>;
fn compter(e: &Etat, champ: &str, nom: &str) -> Vec<Value> {
    let mut nombres = BTreeMap::<String, usize>::new();
    for p in &e.postes {
        *nombres.entry(texte(&p.fiche[champ])).or_default() += 1;
    }
    nombres.into_iter().map(|(k, n)| json!({(nom):k,"postes":n})).collect()
}
/// Rapports enregistrés, calculés sur le parc du moment.
pub(crate) const RAPPORTS: &[(u32, &str, Calcul)] = &[
    (1, "Postes par version de l’agent", |e| compter(e, "wapt_version", "version")),
    (2, "Postes par site", |e| compter(e, "computer_ad_site", "site")),
    (3, "Paquets en erreur", |e| {
        let erreurs = |p: &&Value| p["install_status"] == "ERROR";
        let lignes = e.postes.iter().flat_map(|p| {
            p.paquets.iter().filter(erreurs).map(|x| json!({"poste":p.nom(),"paquet":x["package"],"version":x["version"]}))
        });
        lignes.collect()
    }),
    // Un rapport sans ligne, puis un rapport dont une colonne ne doit pas sortir.
    (4, "Postes sans antivirus", |_| vec![]),
    (7, "Comptes de service", |_| vec![json!({"compte":"demo","password":"valeur-fictive"})]),
];
pub(super) fn rapports(_: &mut Etat, _: &Demande) -> Reponse {
    let lignes = RAPPORTS.iter().map(|(id, nom, _)| {
        json!({"id":id,"name":nom,"query":"requête fictive","settings":null,"snapshot_data":null,
            "snapshot_date":null,"as_table":true,"as_chart":false})
    });
    Reponse::ok(json!(lignes.collect::<Vec<_>>()))
}
pub(super) fn rapport(e: &mut Etat, d: &Demande) -> Reponse {
    let id = d.nombre("id");
    match RAPPORTS.iter().find(|(n, _, _)| Some(*n as usize) == id) {
        Some((_, _, calcul)) => Reponse::ok(json!(calcul(e))),
        None => Reponse::exception("doesnotexist", "Report not found"),
    }
}

/// Réinstallation des postes : réglages, images et fiches en attente.
pub(crate) struct Images {
    pub(crate) reglages: Vec<Value>,
    pub(crate) sources: Vec<Value>,
    pub(crate) postes: Vec<Value>,
}
pub(super) fn fiche_image(id: i64) -> Value {
    json!({"id":id,"uuid":null,"hostname":null,"mac_addresses":null,"waiting_to_deploy":false,
        "deploy_config_name":null,"product_key":null,"djoin":null,"signature":null,"signed_attributes":null,
        "created_on":"2026-11-02T09:00:00","created_by":"pilote"})
}
impl Default for Images {
    fn default() -> Self {
        let mut fiche = fiche_image(1);
        for (cle, valeur) in [
            ("uuid", "00000000-0000-4000-8000-000000000001"),
            ("hostname", "P990001AA123001"),
            ("mac_addresses", "02:00:00:00:00:01"),
            ("deploy_config_name", "Windows 11 démo"),
        ] {
            fiche[cle] = json!(valeur);
        }
        let reglage = |id: u32, nom: &str, image: &str| {
            json!({"id":id,"name":nom,"os_type":"windows","iso_config_name":image,"isoconfig_name":image,
                "xml_conf":"réglage fictif","script_postinstall":""})
        };
        Self {
            // Le second réglage vise une image absente : la console l’écarte.
            reglages: vec![
                reglage(1, "Windows 11 démo", "Win11-demo"),
                reglage(2, "Windows 10 démo", "Win10-demo"),
            ],
            sources: vec![
                json!({"name":"Win11-demo","hash":"0".repeat(64),"file_exists":"true"}),
                json!({"name":"Win10-demo","hash":"0".repeat(64),"file_exists":"false"}),
            ],
            postes: vec![fiche],
        }
    }
}
pub(super) fn images_postes(e: &mut Etat, d: &Demande) -> Reponse {
    let limite = d.nombre("limit").unwrap_or(2000);
    Reponse::ok(e.images.postes.iter().take(limite).cloned().collect())
}
pub(super) fn images_reglages(e: &mut Etat, _: &Demande) -> Reponse {
    Reponse::ok(json!(e.images.reglages))
}
pub(super) fn images_demarrage(_: &mut Etat, _: &Demande) -> Reponse {
    Reponse::ok(Value::Null)
}
pub(super) fn images_sources(e: &mut Etat, _: &Demande) -> Reponse {
    Reponse::ok(json!(e.images.sources))
}
