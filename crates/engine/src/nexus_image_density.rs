//! NexusOffice: the resolution an exported page picture says it has, so that a PDF made from the
//! picture has a page of the size the picture was drawn from, whatever the resolution.
//!
//! A picture has whole pixels and a page seldom does, and some formats hold the resolution coarsely
//! (JFIF in whole dots per inch, PNG in whole pixels per metre). So a picture says the nearest
//! whole resolution when that leads back to the page, else the one it was drawn at, else the exact
//! one of each side; a fraction is in an Exif block too. `pdfcraft_create` reads both.

use craft_image_codecs::Metadata;

/// How far, in points, the page read back may be from the one drawn: under the point that is
/// promised, with room for the rounding of what is written.
const NEAR: f64 = 0.8;

/// The dots per inch to say for a picture of `pixels` of a page of `points` drawn at `dpi`.
pub(crate) fn said(pixels: (u32, u32), points: (f32, f32), dpi: f64) -> (f32, f32) {
    let sides = [(f64::from(pixels.0), f64::from(points.0)), (f64::from(pixels.1), f64::from(points.1))];
    let near = |dpi: &f64| *dpi > 0.0 && sides.iter().all(|(px, pt)| (px * 72.0 / dpi - pt).abs() <= NEAR);
    if let Some(both) = [dpi.round(), dpi].into_iter().find(near) {
        return (both as f32, both as f32);
    }
    let [x, y] = sides.map(|(px, pt)| {
        let exact = px * 72.0 / pt;
        if exact.is_finite() && exact > 0.0 { exact as f32 } else { dpi as f32 }
    });
    (x, y)
}

/// The metadata of a PNG or JPEG that says it has `dpi` dots per inch each way.
pub(crate) fn metadata(dpi: (f32, f32)) -> Metadata {
    let whole = dpi.0.fract() == 0.0 && dpi.1.fract() == 0.0;
    Metadata { dpi: Some(dpi), exif: (!whole).then(exif), ..Metadata::default() }
}

/// An Exif block with the two resolutions (in dots per inch) and nothing else. The encoders put the
/// picture's own numbers in.
fn exif() -> Vec<u8> {
    let mut block = b"II*\0\x08\0\0\0\x03\0".to_vec();
    // XResolution and YResolution: one RATIONAL each, after the directory. ResolutionUnit: inch.
    for (tag, kind, value) in [(0x011A_u16, 5_u16, 50_u32), (0x011B, 5, 58), (0x0128, 3, 2)] {
        block.extend(tag.to_le_bytes());
        block.extend(kind.to_le_bytes());
        block.extend(1_u32.to_le_bytes());
        block.extend(value.to_le_bytes());
    }
    block.extend([0; 4]);
    for number in [72_u32, 1, 72, 1] {
        block.extend(number.to_le_bytes());
    }
    block
}

#[cfg(test)]
mod tests {
    use crate::export::{Exporter, ImageFormat};
    use crate::{ImageResolution, Session};

    /// The page sizes, in points, of the document `bytes`.
    fn sizes(session: &mut Session, name: &str, bytes: std::sync::Arc<Vec<u8>>) -> (crate::DocId, Vec<(f32, f32)>) {
        let id = session.open_new(name, bytes).unwrap();
        (id, session.get(id).unwrap().info.pages.iter().map(|p| (p.width, p.height)).collect())
    }

    /// Pages exported as pictures and made into a PDF again have their size back, within a point:
    /// A4, one with a fraction of a pixel either way, a small one and one too large to be drawn at
    /// the resolution asked for.
    #[test]
    fn a_page_exported_as_a_picture_comes_back_at_its_size() {
        let all: &[f64] = &[18.0, 72.0, 96.0, 98.4, 150.0, 300.0];
        // Too large for 300 dpi: drawn at 65.536, which JPEG and PNG can't hold.
        for (width, height, resolutions) in [(595.28, 841.89, all), (300.0, 300.0, all), (100.3, 57.7, all), (300.0, 9000.0, &all[5..])] {
            let mut session = Session::new();
            let blank = session.create_blank(width, height, 1).unwrap();
            let (id, drawn) = sizes(&mut session, "a.pdf", blank);
            for format in [ImageFormat::Png, ImageFormat::Jpeg { quality: 85 }, ImageFormat::Tiff] {
                for &dpi in resolutions {
                    let picture = Exporter::new(session.get(id).unwrap()).image(0, dpi, format).unwrap();
                    let name = format!("a.{}", format.extension());
                    let made = session.create_from_images(&[(name, picture)]).unwrap();
                    let (made, back) = sizes(&mut session, "b.pdf", made);
                    let what = format!("{width} x {height} as {} at {dpi} dpi: {back:?}", format.label());
                    assert!(back.len() == 1 && (back[0].0 - drawn[0].0).abs() < 1.0 && (back[0].1 - drawn[0].1).abs() < 1.0, "{what}");
                    session.close(made);
                }
            }
        }
    }

    /// A picture that doesn't say its resolution is still a point a pixel.
    #[test]
    fn a_picture_without_a_resolution_is_a_point_a_pixel() {
        let session = &mut Session::new();
        let picture = crate::export::encode_png(150, 90, &[255; 150 * 90 * 4]).unwrap();
        let made = session.create_from_images_with_resolution(&[("a.png".into(), picture)], ImageResolution::Embedded).unwrap();
        assert_eq!(sizes(session, "a.pdf", made).1, [(150.0, 90.0)]);
    }
}
