//! Pages taken with the camera, put together as one PDF: each JPEG becomes a page, stored as
//! it is (no re-encoding), sized as if scanned at 150 dpi. [`crate::scan::page_pictures`]
//! reads the pages back out for text recognition.
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Document, Object, Stream};

/// Pixels per inch the page size assumes.
const DPI: f32 = 150.0;
/// The most pages one scan can have.
pub const MAX_PAGES: usize = 200;

/// Width, height and colour components of a baseline or progressive JPEG, from its frame header.
pub fn jpeg_size(bytes: &[u8]) -> Option<(u32, u32, u8)> {
    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut i = 2;
    while i + 4 <= bytes.len() {
        if bytes[i] != 0xFF {
            i += 1;
            continue;
        }
        let marker = bytes[i + 1];
        // Fill bytes and markers without a length.
        if marker == 0xFF || marker == 0x01 || (0xD0..=0xD9).contains(&marker) {
            i += if marker == 0xFF { 1 } else { 2 };
            continue;
        }
        let len = u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]) as usize;
        let sof = matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC);
        if sof {
            let s = bytes.get(i + 4..i + 10)?;
            let h = u16::from_be_bytes([s[1], s[2]]) as u32;
            let w = u16::from_be_bytes([s[3], s[4]]) as u32;
            let comps = s[5];
            return (w > 0 && h > 0).then_some((w, h, comps));
        }
        i += 2 + len;
    }
    None
}

/// The dots per inch a JPEG says it was scanned at (its JFIF header), when that is believable
/// for a scan. Camera pictures say 72 or nothing; those are sized at 150 dpi instead.
pub fn jpeg_dpi(bytes: &[u8]) -> Option<f32> {
    if !bytes.starts_with(&[0xFF, 0xD8, 0xFF, 0xE0]) {
        return None;
    }
    let app0 = bytes.get(6..18)?;
    if &app0[..5] != b"JFIF\0" {
        return None;
    }
    let units = app0[7];
    let x = u16::from_be_bytes([app0[8], app0[9]]) as f32;
    let dpi = match units {
        1 => x,
        2 => x * 2.54,
        _ => return None,
    };
    (100.0..=1200.0).contains(&dpi).then_some(dpi)
}

/// One PDF with a page per JPEG, in order.
pub fn jpegs_to_pdf(pages: &[Vec<u8>]) -> Result<Vec<u8>, String> {
    if pages.is_empty() {
        return Err("Take at least one page.".into());
    }
    if pages.len() > MAX_PAGES {
        return Err(format!("A scan can have at most {MAX_PAGES} pages."));
    }
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let mut kids = vec![];
    for (n, jpeg) in pages.iter().enumerate() {
        let (w, h, comps) =
            jpeg_size(jpeg).ok_or_else(|| format!("Page {} isn't a JPEG picture.", n + 1))?;
        let space = match comps {
            1 => "DeviceGray",
            4 => "DeviceCMYK",
            _ => "DeviceRGB",
        };
        let image = Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Image",
                "Width" => w as i64,
                "Height" => h as i64,
                "ColorSpace" => space,
                "BitsPerComponent" => 8,
                "Filter" => "DCTDecode",
            },
            jpeg.clone(),
        );
        let image_id = doc.add_object(image);
        let dpi = jpeg_dpi(jpeg).unwrap_or(DPI);
        let (pw, ph) = (w as f32 * 72.0 / dpi, h as f32 * 72.0 / dpi);
        let content = Content {
            operations: vec![
                Operation::new("q", vec![]),
                Operation::new(
                    "cm",
                    vec![pw.into(), 0.into(), 0.into(), ph.into(), 0.into(), 0.into()],
                ),
                Operation::new("Do", vec!["Im0".into()]),
                Operation::new("Q", vec![]),
            ],
        };
        let content_id = doc.add_object(Stream::new(
            dictionary! {},
            content.encode().map_err(|e| e.to_string())?,
        ));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), pw.into(), ph.into()],
            "Contents" => content_id,
            "Resources" => dictionary! {
                "XObject" => dictionary! { "Im0" => image_id },
            },
        });
        kids.push(Object::Reference(page_id));
    }
    let count = kids.len() as i64;
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => kids,
            "Count" => count,
        }),
    );
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog);
    let mut out = vec![];
    doc.save_to(&mut out).map_err(|e| e.to_string())?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The smallest JPEG-shaped bytes with a frame header: enough for the PDF and for reading back.
    pub(crate) fn tiny_jpeg(w: u16, h: u16, tag: u8) -> Vec<u8> {
        let mut b = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00];
        b.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x11, 0x08]);
        b.extend_from_slice(&h.to_be_bytes());
        b.extend_from_slice(&w.to_be_bytes());
        b.extend_from_slice(&[0x03, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]);
        b.extend_from_slice(&[0xFF, 0xD9, tag]);
        b
    }

    /// A JPEG whose JFIF header says it was scanned at `dpi`.
    fn scanned_jpeg(w: u16, h: u16, dpi: u16, units: u8) -> Vec<u8> {
        let mut b = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
        b.extend_from_slice(b"JFIF\0");
        b.extend_from_slice(&[1, 1, units]);
        b.extend_from_slice(&dpi.to_be_bytes());
        b.extend_from_slice(&dpi.to_be_bytes());
        b.extend_from_slice(&[0, 0]);
        b.extend_from_slice(&tiny_jpeg(w, h, 0)[8..]);
        b
    }

    #[test]
    fn scanner_pages_are_sized_by_their_dpi() {
        let page = scanned_jpeg(2550, 3300, 300, 1);
        assert_eq!(jpeg_dpi(&page), Some(300.0));
        assert_eq!(jpeg_size(&page), Some((2550, 3300, 3)));
        assert_eq!(
            jpeg_dpi(&scanned_jpeg(10, 10, 72, 1)),
            None,
            "camera 72 dpi is ignored"
        );
        assert_eq!(
            jpeg_dpi(&scanned_jpeg(10, 10, 118, 2)).map(f32::round),
            Some(300.0)
        );
        assert_eq!(jpeg_dpi(&tiny_jpeg(10, 10, 0)), None);
        let pdf = jpegs_to_pdf(&[page]).unwrap();
        let doc = Document::load_mem(&pdf).unwrap();
        let first = *doc.get_pages().values().next().unwrap();
        let mb = doc
            .get_dictionary(first)
            .unwrap()
            .get(b"MediaBox")
            .unwrap()
            .as_array()
            .unwrap()
            .clone();
        assert_eq!(mb[2].as_float().unwrap().round(), 612.0);
        assert_eq!(mb[3].as_float().unwrap().round(), 792.0);
    }

    #[test]
    fn reads_a_jpeg_frame_size() {
        assert_eq!(jpeg_size(&tiny_jpeg(1200, 1600, 0)), Some((1200, 1600, 3)));
        assert_eq!(jpeg_size(b"\x89PNG"), None);
        assert_eq!(jpeg_size(&[0xFF, 0xD8, 0xFF]), None);
    }

    #[test]
    fn pages_go_into_one_pdf_and_come_back_out_in_order() {
        let pages = vec![tiny_jpeg(1275, 1650, 1), tiny_jpeg(1275, 1650, 2)];
        let pdf = jpegs_to_pdf(&pages).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        let doc = Document::load_mem(&pdf).unwrap();
        assert_eq!(doc.get_pages().len(), 2);
        // 1275 x 1650 pixels at 150 dpi is US Letter.
        let first = *doc.get_pages().values().next().unwrap();
        let mb = doc
            .get_dictionary(first)
            .unwrap()
            .get(b"MediaBox")
            .unwrap()
            .as_array()
            .unwrap()
            .clone();
        assert_eq!(mb[2].as_float().unwrap().round(), 612.0);
        assert_eq!(mb[3].as_float().unwrap().round(), 792.0);
        assert_eq!(crate::scan::page_pictures(&pdf), pages);
    }

    #[test]
    fn refuses_no_pages_too_many_or_not_a_jpeg() {
        assert!(jpegs_to_pdf(&[]).is_err());
        assert!(jpegs_to_pdf(&vec![tiny_jpeg(10, 10, 0); MAX_PAGES + 1]).is_err());
        let e = jpegs_to_pdf(&[tiny_jpeg(10, 10, 0), b"nope".to_vec()]).unwrap_err();
        assert!(e.contains("Page 2"), "{e}");
    }
}
