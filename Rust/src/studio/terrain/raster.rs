//! Fonds facultatifs. Le contrôleur ne reçoit ni URL ni coordonnées de la page.
//! Le découpage est arrondi vers l’extérieur sur une grille géographique.
//! WMS 1.3.0, EPSG:4326 : latitude puis longitude, du sud-ouest au nord-est.
use super::{json, Point, Value};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::time::Duration;

#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub center: Point,
    pub scale: f64,
}

struct Request {
    url: String,
    rect: [f64; 4],
}

impl Frame {
    fn request(self, kind: &str) -> Option<Request> {
        let layer = match kind {
            "plan" => "GEOGRAPHICALGRIDSYSTEMS.PLANIGNV2",
            "photo" => "ORTHOIMAGERY.ORTHOPHOTOS",
            _ => return None,
        };
        let (lat, lon) = self.center;
        let sy = self.scale;
        let sx = sy * lat.to_radians().cos();
        if !sx.is_finite() || !(1.0..=100_000.).contains(&sy) || sx <= 0. {
            return None;
        }
        let step = 2f64.powf((70. / sy).log2().ceil()).max(1. / 1024.);
        let down = |v: f64| (v / step).floor() * step;
        let up = |v: f64| (v / step).ceil() * step;
        let south = down(lat - 207. / sy);
        let north = up(lat + 193. / sy);
        let west = down(lon - 320. / sx);
        let east = up(lon + 320. / sx);
        if south < -80. || north > 80. || west < -180. || east > 180. {
            return None;
        }
        Some(Request {
            url: format!("https://data.geopf.fr/wms-r?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS={layer}&STYLES=normal&FORMAT=image/jpeg&CRS=EPSG:4326&BBOX={south},{west},{north},{east}&WIDTH=1600&HEIGHT=1000"),
            rect: [320. + (west - lon) * sx, 193. - (north - lat) * sy,
                (east - west) * sx, (north - south) * sy],
        })
    }
}

// Connexion indépendante de WAPT. Aucune identité, redirection ou persistance.
fn download(url: &str) -> Option<String> {
    // Pendant une recette au clic, aucun fond n’est demandé au réseau.
    #[cfg(test)]
    if crate::http::banc::isole() {
        return None;
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .proxy(None)
        .user_agent("WAPTEXT")
        .timeout_connect(Some(Duration::from_secs(3)))
        .timeout_global(Some(Duration::from_secs(8)))
        .build()
        .into();
    let mut res = agent.get(url).call().ok()?;
    if res.status() != 200
        || res
            .headers()
            .get("content-type")?
            .to_str()
            .ok()?
            .split(';')
            .next()?
            != "image/jpeg"
    {
        return None;
    }
    let bytes = res
        .body_mut()
        .with_config()
        .limit(2 * 1024 * 1024)
        .read_to_vec()
        .ok()?;
    if !bytes.starts_with(&[255, 216, 255]) || !bytes.ends_with(&[255, 217]) {
        return None;
    }
    Some(STANDARD.encode(bytes))
}

#[derive(Default)]
pub(super) struct Cache(Option<(String, String, u64)>);
impl Cache {
    pub fn render(&mut self, frame: Frame, kind: &str) -> Option<Value> {
        let Request {
            url,
            rect: [x, y, width, height],
        } = frame.request(kind)?;
        if !self.0.as_ref().is_some_and(|(key, ..)| key == &url) {
            let jpeg = download(&url)?;
            let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            self.0 = Some((url, jpeg, at));
        }
        let (_, jpeg, at) = self.0.as_ref()?;
        Some(
            json!({"kind":kind, "jpeg":jpeg, "at":at, "x":x, "y":y, "width":width, "height":height}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rounded_extent_covers_view_and_maps_center_on_local_anchor() {
        let frame = Frame {
            center: (48.85661, 2.35222),
            scale: 452.,
        };
        let r = frame.request("photo").unwrap();
        assert!(r.url.starts_with("https://data.geopf.fr/wms-r?"));
        assert!(!r.url.contains("48.85661") && !r.url.contains("2.35222"));
        assert!(r.url.contains("ORTHOIMAGERY.ORTHOPHOTOS"));
        let [x, y, w, h] = r.rect;
        assert!(x <= 0. && y <= 0. && x + w >= 640. && y + h >= 400.);
        let bbox: Vec<f64> = r
            .url
            .split("BBOX=")
            .nth(1)
            .unwrap()
            .split('&')
            .next()
            .unwrap()
            .split(',')
            .map(|s| s.parse().unwrap())
            .collect();
        assert!((x + (frame.center.1 - bbox[1]) / (bbox[3] - bbox[1]) * w - 320.).abs() < 1e-8);
        assert!((y + (bbox[2] - frame.center.0) / (bbox[2] - bbox[0]) * h - 193.).abs() < 1e-8);
        let mut cache = Cache(Some((r.url, "image témoin".into(), 1_798_000_000)));
        assert_eq!(
            cache.render(frame, "photo").unwrap()["jpeg"],
            "image témoin"
        );
        assert!(frame
            .request("plan")
            .unwrap()
            .url
            .contains("GEOGRAPHICALGRIDSYSTEMS.PLANIGNV2"));
        assert!(frame.request("photo&name=interdit").is_none());
        for center in [(0., 179.99), (85., 10.), (-89., 10.)] {
            assert!(Frame { center, ..frame }.request("photo").is_none());
        }
    }
}
