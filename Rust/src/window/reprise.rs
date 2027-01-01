//! La fenêtre principale est seule habilitée à transmettre un plan d'affichage.
//! Les positions réelles viennent exclusivement des cadres Win32 du thread STA.
use super::*;
use crate::{
    controller::seconde::Lien,
    ecrans::{Plan, Position},
    prefs,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use webview2_com::ExecuteScriptCompletedHandler;

#[derive(Default)]
struct Session {
    depart: Option<Plan>,
    active: bool,
    initialisee: bool,
    bureau: Option<Value>,
    // Autorisations à usage unique, pour les seules sections de ce lancement.
    ouvertures: BTreeMap<String, (u64, Position)>,
    depuis: Option<Instant>,
    aboutie: bool,
    suspendues: Option<Vec<String>>,
    reprise_connexion: bool,
}
thread_local! {static ETAT: RefCell<Session> = RefCell::default();}

pub(super) fn initialiser(h: HWND) -> SHOW_WINDOW_CMD {
    let ancienne = prefs::fenetres(None);
    let active =
        ancienne.is_ok() && ancienne.as_ref().ok().and_then(|v| v.as_deref()) != Some("off");
    let depart = ancienne.ok().flatten().as_deref().and_then(Plan::lire);
    let agrandie = depart.as_ref().is_some_and(|p| {
        placement::reprendre(h, &p.principale, true).is_some() && p.principale.agrandi
    });
    ETAT.set(Session {
        active,
        depart,
        ..Default::default()
    });
    if agrandie {
        SW_SHOWMAXIMIZED
    } else {
        SW_SHOWNORMAL
    }
}

fn envoyer(v: &ICoreWebView2, argument: Value) {
    let script = format!("window.wxDisposition?.({argument})");
    unsafe {
        let _ = v.ExecuteScript(
            &HSTRING::from(script),
            &ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(()))),
        );
    }
}

pub(super) fn prendre(nom: &str, generation: u64) -> Option<Position> {
    ETAT.with_borrow_mut(|s| {
        if s.depuis?.elapsed() > TIMEOUT {
            s.ouvertures.clear();
            return None;
        }
        let (g, p) = s.ouvertures.remove(nom)?;
        (g == generation).then_some(p)
    })
}

pub(super) fn enregistrer(h: HWND, lien: &Lien, explicite: bool) -> Option<()> {
    if !lien.placement() {
        return None;
    }
    let bureau = ETAT.with_borrow(|s| {
        if explicite || (s.active && s.aboutie && s.ouvertures.is_empty()) {
            s.bureau.clone()
        } else {
            None
        }
    })?;
    let plan = Plan {
        version: 1,
        principale: placement::position(h)?,
        onglets: onglets::positions(lien)?,
        bureau,
    };
    let texte = plan.texte()?;
    if prefs::fenetres(Some(&texte)).ok().flatten().as_deref() != Some(&texte) {
        return None;
    }
    ETAT.with_borrow_mut(|s| s.active = true);
    Some(())
}

pub(super) fn message(v: &ICoreWebView2, lien: &Lien, json: &str) {
    if json.len() > 16384 {
        return;
    }
    let Ok(data) = serde_json::from_str::<String>(json) else {
        return;
    };
    let Some(commande) = data.strip_prefix("Disposition:") else {
        return;
    };
    match commande {
        // Le dialogue de la première connexion rend les onglets au bureau.
        // Après accord, ne reproposer que ceux encore détachés juste avant lui.
        cmd if cmd.starts_with("pause:") => ETAT.with_borrow_mut(|s| {
            if s.reprise_connexion || !s.aboutie || !s.active || s.depart.is_none() {
                return;
            }
            if let Ok(ids) = serde_json::from_str::<Vec<String>>(&cmd[6..]) {
                s.suspendues = Some(
                    ids.into_iter()
                        .filter(|k| s.depart.as_ref().is_some_and(|p| p.onglets.contains_key(k)))
                        .collect(),
                );
                s.aboutie = false;
            }
        }),
        "pret" | "connexion" => {
            let init = ETAT.with_borrow_mut(|s| {
                let filtre=if commande=="connexion"{
                    if s.reprise_connexion || !s.active {return None}
                    let ids=s.suspendues.take()?;
                    s.reprise_connexion=true;
                    Some(ids)
                }else{
                    if s.initialisee{return None}
                    s.initialisee=true;
                    None
                };
                let mut bureau = None;
                if let Some(p) = &s.depart {
                    bureau = s.bureau.clone().or_else(||Some(p.bureau.clone()));
                    for (id, pos) in &p.onglets {
                        if filtre.as_ref().is_some_and(|ids|!ids.contains(id)){continue}
                        let nom = format!("WAPTEXT_{id}");
                        if let Some(g) = lien.onglet(&nom) {
                            s.ouvertures.insert(nom, (g, pos.clone()));
                        }
                    }
                    s.depuis = Some(Instant::now());
                }
                let onglets = s
                    .ouvertures
                    .keys()
                    .filter_map(|k| k.strip_prefix("WAPTEXT_"))
                    .collect::<Vec<_>>();
                Some(json!({"active":s.active,"bureau":bureau,"onglets":onglets,"connexion":filtre.is_some()}))
            });
            if let Some(init) = init {
                envoyer(v, init)
            }
        }
        "fin" => ETAT.with_borrow_mut(|s| s.aboutie = s.initialisee),
        "oublier" => {
            let ok = prefs::fenetres(Some("off")).ok().flatten().as_deref() == Some("off");
            if ok {
                ETAT.with_borrow_mut(|s| {
                    s.active = false;
                    s.depart = None;
                    s.suspendues = None;
                    s.ouvertures.clear()
                })
            }
            envoyer(v, json!({"oublie":ok}));
        }
        cmd => {
            let Some((action, texte)) = cmd.split_once(':') else {
                return;
            };
            if !matches!(action, "manuel" | "etat") || !lien.placement() {
                return;
            }
            let valeur = serde_json::from_str::<Value>(texte)
                .ok()
                .filter(prefs::disposition);
            ETAT.with_borrow_mut(|s| s.bureau = valeur);
            if action == "manuel" {
                let h = HWND(OWNER.load(std::sync::atomic::Ordering::Acquire) as _);
                envoyer(v, json!({"sauve":enregistrer(h,lien,true).is_some()}));
            }
        }
    }
}
