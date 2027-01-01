//! Texte, carte des sites et notes de l’orateur. Le texte vient du technicien, la carte d’un tracé
//! embarqué. Aucun des deux ne contient de fonction, de lien ou de nom de poste ajouté ici.
use super::*;

pub(super) struct Text<'a> {
    pub title: &'a str,
    pub text: &'a str,
}
pub(super) fn text_block(v: &Value) -> Result<Text<'_>> {
    Ok(Text { title: super::text(&v["title"], 80)?, text: super::text(&v["text"], 1200)? })
}

type Point = (f64, f64);
struct Pin<'a> {
    at: Point,
    /// Position réelle du site quand le repère a dû s’écarter.
    from: Point,
    label: &'a str,
    count: &'a str,
    shape: usize,
}
struct Look<'a> {
    color: &'a str,
    word: &'a str,
    points: Vec<Point>,
}
/// Dessin préparé par la carte hors ligne, dans un cadre de 640 × 360.
pub(super) struct Map<'a> {
    land: Vec<Vec<Point>>,
    looks: Vec<Look<'a>>,
    pins: Vec<Pin<'a>>,
    note: &'a str,
}
const FRAME: Point = (640., 360.);
fn point(x: &Value, y: &Value) -> Result<Point> {
    let p = (number(x)?, number(y)?);
    if p.0.abs() > 20_000. || p.1.abs() > 20_000. {
        return Err(BAD.into());
    }
    Ok(p)
}
fn ring(v: &Value) -> Result<Vec<Point>> {
    let list = v.as_array().filter(|a| a.len() >= 6 && a.len() % 2 == 0).ok_or(BAD)?;
    list.chunks_exact(2).map(|p| point(&p[0], &p[1])).collect()
}
pub(super) fn map(v: &Value) -> Result<Map<'_>> {
    let list = |key: &str, max: usize| v[key].as_array().filter(|a| a.len() <= max).ok_or(BAD);
    let land = list("land", 1000)?.iter().map(ring).collect::<Result<Vec<_>>>()?;
    if land.iter().map(Vec::len).sum::<usize>() > 60_000 {
        return Err(LARGE.into());
    }
    let looks = list("looks", 8)?
        .iter()
        .map(|l| Ok(Look { color: hue(&l["color"])?, word: super::text(&l["word"], 40)?, points: ring(&l["points"])? }))
        .collect::<Result<Vec<_>>>()?;
    let pins = list("pins", 600)?
        .iter()
        .map(|p| {
            let shape = p["look"].as_u64().map(|n| n as usize).filter(|n| *n < looks.len()).ok_or(BAD)?;
            Ok(Pin {
                at: point(&p["x"], &p["y"])?,
                from: point(&p["ax"], &p["ay"])?,
                label: super::text(&p["label"], 12)?,
                count: super::text(&p["count"], 12)?,
                shape,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Map { land, looks, pins, note: super::text(&v["note"], 300)? })
}

/// Coupe aux espaces, puis dans le mot s’il ne tient pas seul.
fn wrap(s: &str, max: f64) -> Vec<String> {
    let mut lines = Vec::new();
    for source in s.lines() {
        let mut line = String::new();
        for word in source.split(' ') {
            let next = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
            if width(&next) <= max {
                line = next;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            for c in word.chars() {
                if !line.is_empty() && width(&line) + unit(c) > max {
                    lines.push(std::mem::take(&mut line));
                }
                line.push(c);
            }
        }
        lines.push(line);
    }
    lines
}

impl<'a> Scene<'a> {
    pub(super) fn prose(&mut self, t: &Text<'a>, Rect(x, y, dx, dy): Rect) {
        self.fill(LINE, Rect(x, y, dx, dy));
        self.fill(WHITE, Rect(x + 1., y + 1., dx - 2., dy - 2.));
        self.fill(ACCENT, Rect(x, y, 5., dy));
        let pad = (dx / 22.).min(dy / 9.).clamp(5., 34.);
        let (left, wide) = (x + pad + 5., dx - 2. * pad - 5.);
        let mut top = y + pad;
        if !t.title.trim().is_empty() {
            let size = (dy * 0.15).min(wide / width(t.title).max(1.)).clamp(9., 44.);
            self.text(INK, Rect(left, top, wide, size), true, t.title);
            top += size * 1.6;
        }
        let room = y + dy - pad - top;
        if t.text.trim().is_empty() || room < 9. {
            return;
        }
        let mut size = 30_f64;
        let mut lines = wrap(t.text, wide / size);
        while size > 10. && lines.len() as f64 * size * 1.4 > room {
            size -= 1.;
            lines = wrap(t.text, wide / size);
        }
        let fit = ((room / (size * 1.4)) as usize).max(1);
        // Une coupure se dit. Le texte entier reste dans les données du fichier HTML et d’Excel.
        if lines.len() > fit {
            lines.truncate(fit);
            if let Some(last) = lines.last_mut() {
                *last = "… suite non affichée".into();
            }
        }
        for (i, line) in lines.iter().enumerate() {
            self.text(INK, Rect(left, top + i as f64 * size * 1.4, wide, size), false, line);
        }
    }

    pub(super) fn map(&mut self, m: &Map<'a>, Rect(x, y, dx, dy): Rect) {
        self.fill(LINE, Rect(x, y, dx, dy));
        self.fill("EDF3F9", Rect(x + 1., y + 1., dx - 2., dy - 2.));
        let foot = if dy >= 150. { 38. } else { 0. };
        let scale = ((dx - 8.) / FRAME.0).min((dy - foot - 8.) / FRAME.1);
        let origin = (x + (dx - FRAME.0 * scale) / 2., y + 4. + (dy - foot - 8. - FRAME.1 * scale) / 2.);
        let place = |p: &Point| (origin.0 + p.0 * scale, origin.1 + p.1 * scale);
        let land = m.land.iter().map(|r| r.iter().map(place).collect()).collect::<Vec<Vec<_>>>();
        if !land.is_empty() {
            self.0.push(("C3D2E1", Shape::Area(land)));
        }
        let size = (11. * scale).clamp(6., 20.);
        for pin in &m.pins {
            let look = &m.looks[pin.shape];
            let (at, from) = (place(&pin.at), place(&pin.from));
            if (at.0 - from.0).hypot(at.1 - from.1) > 1. {
                self.segment(look.color, from, at);
            }
            let k = scale.clamp(0.55, 1.6);
            self.polygon(look.color, look.points.iter().map(|p| (at.0 + p.0 * k, at.1 + p.1 * k)).collect());
            for (line, s) in [pin.label, pin.count].into_iter().enumerate() {
                let w = (width(s) * size).min(40. * k);
                let top = at.1 - size * 1.05 + line as f64 * size * 1.1;
                self.text(WHITE, Rect(at.0 - w / 2., top, w + 2., size), line == 0, s);
            }
        }
        if foot > 0. {
            let mut left = x + 10.;
            for look in m.looks.iter().enumerate().filter(|(i, _)| m.pins.iter().any(|p| p.shape == *i)).map(|(_, l)| l) {
                self.polygon(look.color, look.points.iter().map(|p| (left + 9. + p.0 * 0.4, y + dy - 28. + p.1 * 0.4)).collect());
                let w = width(look.word) * 12. + 4.;
                if left + 24. + w > x + dx {
                    break;
                }
                self.text(INK, Rect(left + 22., y + dy - 34., w, 12.), false, look.word);
                left += w + 36.;
            }
            self.text(MUTED, Rect(x + 10., y + dy - 16., dx - 20., 11.), false, m.note);
        }
    }
}

const NOTES: &str = r#"<p:sp><p:nvSpPr><p:cNvPr id="3" name="Remarques"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr>"#;
pub(super) fn notes(s: &str) -> String {
    let mut out = format!(
        r#"<p:notes {PPT}><p:cSld>{TREE}<p:sp><p:nvSpPr><p:cNvPr id="2" name="Diapo"/><p:cNvSpPr><a:spLocks noGrp="1" noRot="1" noChangeAspect="1"/></p:cNvSpPr><p:nvPr><p:ph type="sldImg"/></p:nvPr></p:nvSpPr><p:spPr/></p:sp>{NOTES}<p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/>"#
    );
    for line in s.lines() {
        let _ = write!(out, r#"<a:p><a:r><a:rPr lang="fr-FR"/><a:t>{}</a:t></a:r></a:p>"#, xml(line));
    }
    out.push_str("</p:txBody></p:sp></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:notes>");
    out
}
/// Le masque des remarques a son propre thème : PowerPoint répare un fichier qui partage celui des diapos.
pub(super) fn notes_master(book: &mut Office) -> Result<()> {
    book.part("ppt/theme/theme2.xml", "theme", &theme())?;
    book.part(
        "ppt/notesMasters/notesMaster1.xml",
        "presentationml.notesMaster",
        &format!(
            r#"<p:notesMaster {PPT}><p:cSld><p:bg><p:bgRef idx="1001"><a:schemeClr val="bg1"/></p:bgRef></p:bg>{TREE}<p:sp><p:nvSpPr><p:cNvPr id="2" name="Diapo"/><p:cNvSpPr><a:spLocks noGrp="1" noRot="1" noChangeAspect="1"/></p:cNvSpPr><p:nvPr><p:ph type="sldImg" idx="2"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x="685800" y="1143000"/><a:ext cx="5486400" cy="3086100"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/><a:ln w="12700"><a:solidFill><a:prstClr val="black"/></a:solidFill></a:ln></p:spPr></p:sp>{NOTES}<p:spPr><a:xfrm><a:off x="685800" y="4400550"/><a:ext cx="5486400" cy="3600450"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="fr-FR"/><a:t>Remarques</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld><p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/></p:notesMaster>"#
        ),
    )?;
    book.rels("ppt/notesMasters/_rels/notesMaster1.xml.rels", &[("theme", "../theme/theme2.xml".into())])
}
