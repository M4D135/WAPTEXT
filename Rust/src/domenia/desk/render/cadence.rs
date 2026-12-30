use super::*;
fn number(s: &mut String, p: &Value, k: &str, label: &str, min: u64, max: u64, default: u64) {
    let _ = write!(
        s,
        r#"<label class="field">{label}<input type="number" name="{k}" min="{min}" max="{max}" value="{}" required></label>"#,
        limit(p, k, default)
    );
}
pub(super) fn form(s: &mut String, p: &Value) {
    let c = &p["cadence"];
    let batch = limit(p, "batch", 5);
    s.push_str(r#"<form class="stack ad-cadence-form"><div class="between"><h3>Profil de collecte et fraîcheur par famille</h3><label class="field">Préremplir les réglages<select class="ad-presets"><option value="saved">Valeurs enregistrées</option><option value="support">Assistance</option><option value="inventory">Inventaire</option><option value="light">Liaison lente</option></select></label></div>
    <small>Le profil proposé reste modifiable avant enregistrement. Chaque lot démarre sur demande, avec une seule lecture à la fois.</small>
    <h4>Lots autorisés · heures UTC</h4><div class="ad-cadences">"#);
    for (name, k, a, b, target, default) in [
        ("Campagnes", "batch", "start", "end", p, 5),
        (
            "Widgets expirés",
            "widgetBatch",
            "widgetStart",
            "widgetEnd",
            c,
            batch,
        ),
        (
            "Sondes expirées",
            "probeBatch",
            "probeStart",
            "probeEnd",
            c,
            5,
        ),
    ] {
        let _ = write!(s, r#"<div class="ad-family" role="group" aria-label="{name}"><strong>{name}</strong>"#);
        number(s, target, k, "Lectures par lot", 1, 20, default);
        number(s, target, a, "Début inclus", 0, 23, 0);
        number(s, target, b, "Fin exclue", 1, 24, 24);
        s.push_str("</div>");
    }
    s.push_str(r#"</div><small>Les actions individuelles sur les widgets et sondes restent disponibles. Le relevé volontaire de toutes les sondes travaille uniquement en mémoire.</small>
    <h4>Validité des lectures</h4><div class="ad-cadences">"#);
    number(s, p, "hours", "Copies hors ligne (h)", 1, 720, 24);
    number(
        s,
        p,
        "widgetMinutes",
        "Nouveaux widgets (min)",
        5,
        10080,
        60,
    );
    number(s, p, "probeMinutes", "Nouvelles sondes (min)", 5, 10080, 60);
    number(
        s,
        p,
        "campaignMinutes",
        "Campagnes par défaut (min)",
        5,
        10080,
        60,
    );
    for (k, name) in [
        ("userMinutes", "Utilisateurs"),
        ("computerMinutes", "Ordinateurs"),
        ("groupMinutes", "Groupes"),
    ] {
        let _ = write!(
            s,
            r#"<label class="field">{name} (min)<input type="number" name="{k}" min="5" max="10080" placeholder="Par défaut" value="{}"></label>"#,
            c[k].as_u64().map(|n| n.to_string()).unwrap_or_default()
        );
    }
    number(s, c, "slowMs", "Lecture lente dès (ms)", 100, 60000, 2000);
    s.push_str(r#"</div><small>Les types d’objet laissés vides suivent la valeur des campagnes. Les widgets et sondes déjà configurés conservent leur propre validité.</small><div class="actions"><button class="soft" data-op="deskPolicy">Enregistrer le profil</button><small role="status" class="ad-preset-info"></small></div></form>"#);
}
