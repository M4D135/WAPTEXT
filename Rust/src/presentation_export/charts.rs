//! Anneaux, barres et colonnes en graphiques PowerPoint. Les valeurs sont celles du dessin
//! standard. Le classeur joint permet « Modifier les données ».
use super::*;

const CHART: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
const DRAW: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

pub(super) fn fits(w: &Widget) -> bool {
    matches!(w.kind, "ring" | "bar" | "column")
        && w.visible.iter().all(|r| r.1 >= 0.)
        && w.visible.iter().any(|r| r.1 > 0.)
}
fn fill(c: &str) -> String {
    format!(r#"<a:solidFill><a:srgbClr val="{c}"/></a:solidFill>"#)
}
fn letters(size: u32, color: &str) -> String {
    format!(
        r#"<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="{size}">{}</a:defRPr></a:pPr><a:endParaRPr lang="fr-FR"/></a:p></c:txPr>"#,
        fill(color)
    )
}
fn chart(w: &Widget) -> String {
    let (ring, last) = (w.kind == "ring", w.visible.len() + 1);
    let mut out = format!(
        r#"<c:chartSpace xmlns:c="{CHART}" xmlns:a="{DRAW}" xmlns:r="{DOC}"><c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/>"#
    );
    out.push_str(&if ring {
        r#"<c:doughnutChart><c:varyColors val="1"/>"#.to_owned()
    } else {
        format!(
            r#"<c:barChart><c:barDir val="{}"/><c:grouping val="clustered"/><c:varyColors val="0"/>"#,
            if w.kind == "bar" { "bar" } else { "col" }
        )
    });
    let _ = write!(
        out,
        r#"<c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:strRef><c:f>Feuil1!$B$1</c:f><c:strCache><c:ptCount val="1"/><c:pt idx="0"><c:v>{}</c:v></c:pt></c:strCache></c:strRef></c:tx><c:spPr>{}</c:spPr>"#,
        xml(w.title),
        fill(w.color)
    );
    if !ring {
        out.push_str(r#"<c:invertIfNegative val="0"/>"#);
    }
    for i in 0..w.visible.len() {
        let color = match w.marks.get(i) {
            Some(m) => m.color,
            None if ring && i > 0 => PALETTE[(i - 1) % PALETTE.len()],
            None => continue,
        };
        let _ = write!(out, r#"<c:dPt><c:idx val="{i}"/>"#);
        if !ring {
            out.push_str(r#"<c:invertIfNegative val="0"/>"#);
        }
        let _ = write!(out, r#"<c:bubble3D val="0"/><c:spPr>{}</c:spPr></c:dPt>"#, fill(color));
    }
    // Une position d’étiquette est interdite sur un anneau.
    let _ = write!(
        out,
        r#"<c:dLbls><c:numFmt formatCode="General" sourceLinked="0"/><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>{}{}<c:showLegendKey val="0"/><c:showVal val="1"/><c:showCatName val="0"/><c:showSerName val="0"/><c:showPercent val="0"/><c:showBubbleSize val="0"/></c:dLbls>"#,
        letters(1000, if ring { WHITE } else { INK }),
        if ring { "" } else { r#"<c:dLblPos val="outEnd"/>"# }
    );
    let _ = write!(out, r#"<c:cat><c:strRef><c:f>Feuil1!$A$2:$A${last}</c:f><c:strCache><c:ptCount val="{}"/>"#, w.visible.len());
    for (i, (label, _)) in w.visible.iter().enumerate() {
        let _ = write!(out, r#"<c:pt idx="{i}"><c:v>{}</c:v></c:pt>"#, xml(label));
    }
    let _ = write!(
        out,
        r#"</c:strCache></c:strRef></c:cat><c:val><c:numRef><c:f>Feuil1!$B$2:$B${last}</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="{}"/>"#,
        w.visible.len()
    );
    for (i, (_, n)) in w.visible.iter().enumerate() {
        let _ = write!(out, r#"<c:pt idx="{i}"><c:v>{n}</c:v></c:pt>"#);
    }
    out.push_str("</c:numCache></c:numRef></c:val></c:ser>");
    if ring {
        out.push_str(r#"<c:firstSliceAng val="0"/><c:holeSize val="60"/></c:doughnutChart>"#);
    } else {
        let bar = w.kind == "bar";
        // La première catégorie reste en haut, comme à l’écran.
        let _ = write!(
            out,
            r#"<c:gapWidth val="60"/><c:axId val="111"/><c:axId val="222"/></c:barChart><c:catAx><c:axId val="111"/><c:scaling><c:orientation val="{}"/></c:scaling><c:delete val="0"/><c:axPos val="{}"/><c:numFmt formatCode="General" sourceLinked="0"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="low"/>{}<c:crossAx val="222"/><c:crosses val="autoZero"/></c:catAx><c:valAx><c:axId val="222"/><c:scaling><c:orientation val="minMax"/><c:min val="0"/></c:scaling><c:delete val="1"/><c:axPos val="{}"/><c:numFmt formatCode="General" sourceLinked="0"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="111"/><c:crosses val="autoZero"/></c:valAx>"#,
            if bar { "maxMin" } else { "minMax" },
            if bar { "l" } else { "b" },
            letters(1000, INK),
            if bar { "t" } else { "l" },
        );
    }
    out.push_str("</c:plotArea>");
    if ring {
        let _ = write!(out, r#"<c:legend><c:legendPos val="r"/><c:overlay val="0"/>{}</c:legend>"#, letters(1000, INK));
    }
    // Sans ce lien, « Modifier les données » ne s’ouvre pas.
    out.push_str(r#"<c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart><c:externalData r:id="rId1"><c:autoUpdate val="0"/></c:externalData></c:chartSpace>"#);
    out
}
fn workbook(w: &Widget) -> Result<Vec<u8>> {
    let mut book = Office::new("xl/workbook.xml")?;
    book.part(
        "xl/workbook.xml",
        "spreadsheetml.sheet.main",
        &format!(r#"<workbook xmlns="{SHEET}" xmlns:r="{DOC}"><sheets><sheet name="Feuil1" sheetId="1" r:id="rId1"/></sheets></workbook>"#),
    )?;
    book.rels(
        "xl/_rels/workbook.xml.rels",
        &[("worksheet", "worksheets/sheet1.xml".into()), ("styles", "styles.xml".into())],
    )?;
    book.part("xl/styles.xml", "spreadsheetml.styles", &styles())?;
    let mut out = format!(r#"<worksheet xmlns="{SHEET}"><cols><col min="1" max="1" width="42" customWidth="1"/></cols><sheetData><row r="1">"#);
    cell(&mut out, 'A', 1, 0, "Libellé");
    cell(&mut out, 'B', 1, 0, w.title);
    out.push_str("</row>");
    for (i, (label, n)) in w.visible.iter().enumerate() {
        let _ = write!(out, r#"<row r="{}">"#, i + 2);
        cell(&mut out, 'A', i + 2, 0, label);
        numeric(&mut out, 'B', i + 2, 0, *n);
        out.push_str("</row>");
    }
    out.push_str("</sheetData></worksheet>");
    book.part("xl/worksheets/sheet1.xml", "spreadsheetml.worksheet", &out)?;
    book.finish()
}
pub(super) fn write(book: &mut Office, n: usize, w: &Widget) -> Result<()> {
    book.part(&format!("ppt/charts/chart{n}.xml"), "drawingml.chart", &chart(w))?;
    book.rels(
        &format!("ppt/charts/_rels/chart{n}.xml.rels"),
        &[("package", format!("../embeddings/Classeur{n}.xlsx"))],
    )?;
    book.book(&format!("ppt/embeddings/Classeur{n}.xlsx"), &workbook(w)?)
}
pub(super) fn frame(id: usize, rel: usize, title: &str, Rect(x, y, w, h): &Rect) -> String {
    format!(
        r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{id}" name="Graphique {id}" descr="{}"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></p:xfrm><a:graphic><a:graphicData uri="{CHART}"><c:chart xmlns:c="{CHART}" r:id="rId{rel}"/></a:graphicData></a:graphic></p:graphicFrame>"#,
        xml(title),
        emu(*x),
        emu(*y),
        emu(*w),
        emu(*h)
    )
}
