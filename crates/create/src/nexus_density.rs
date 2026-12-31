//! NexusOffice: a picture's resolution where its Exif block says it more finely than the format's
//! own field, which holds whole dots per inch (JPEG) or whole pixels per metre (PNG). Pages
//! exported as pictures say it so (`pdfcraft_engine`), and come back at their size.

/// `said`, the dots per inch of the format's own field, or those of the `exif` block when they are
/// the same to the nearest dot. A block that says something else (a camera's 72) isn't followed.
pub(crate) fn finer(said: (f64, f64), exif: Option<&[u8]>) -> (f64, f64) {
    let Some((x, y)) = exif.and_then(craft_image_codecs::exif_resolution).map(|(x, y)| (f64::from(x), f64::from(y))) else { return said };
    if (x - said.0).abs() <= 0.5 && (y - said.1).abs() <= 0.5 { (x, y) } else { said }
}
