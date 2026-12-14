//! The page pictures inside a scanned PDF, as files an OCR engine can open.
//!
//! Scanners store pages three common ways: as JPEG (colour and grey), as raw pixels squeezed
//! with Flate (grey and colour), and as CCITT fax code (black and white, the usual for
//! documents). JPEGs are used as they are; Flate pixels are rewrapped as PNG and fax code as
//! TIFF, both without decoding a single pixel, so nothing here needs an image library.
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::{Compression, Crc};
use lopdf::{Dictionary, Object};
use std::io::{Read, Write};

/// Every page picture an OCR engine could read, in page order.
pub fn page_pictures(pdf: &[u8]) -> Vec<Vec<u8>> {
    pictures_by_page(pdf).into_iter().flatten().collect()
}

/// The pictures on each page, one list per page in page order (empty for a page with none).
pub fn pictures_by_page(pdf: &[u8]) -> Vec<Vec<Vec<u8>>> {
    // A damaged file can make the PDF reader panic; that means no pictures, not a crash.
    crate::no_panic(|| pictures_in(pdf)).unwrap_or_default()
}

fn pictures_in(pdf: &[u8]) -> Vec<Vec<Vec<u8>>> {
    let Ok(doc) = lopdf::Document::load_mem(pdf) else {
        return Vec::new();
    };
    let mut pages = Vec::new();
    for (_, page) in doc.get_pages() {
        let mut out = Vec::new();
        let Ok(images) = doc.get_page_images(page) else {
            pages.push(out);
            continue;
        };
        for img in images {
            let filters = img.filters.clone().unwrap_or_default();
            let parms = decode_parms(img.origin_dict);
            let picture = match filters.as_slice() {
                [f] if f == "DCTDecode" && img.content.starts_with(&[0xFF, 0xD8]) => {
                    Some(img.content.to_vec())
                }
                [f] if f == "FlateDecode" => {
                    colour_space(&doc, img.origin_dict).and_then(|space| {
                        png_from_flate(
                            img.content,
                            img.width,
                            img.height,
                            img.bits_per_component.unwrap_or(8),
                            parms.as_ref(),
                            &space,
                        )
                    })
                }
                [f] if f == "CCITTFaxDecode" => {
                    tiff_from_ccitt(img.content, img.width, img.height, parms.as_ref())
                }
                _ => None,
            };
            out.extend(picture);
        }
        pages.push(out);
    }
    pages
}

fn decode_parms(dict: &Dictionary) -> Option<Dictionary> {
    match dict.get(b"DecodeParms").ok()? {
        Object::Dictionary(d) => Some(d.clone()),
        Object::Array(a) => match a.first()? {
            Object::Dictionary(d) => Some(d.clone()),
            _ => None,
        },
        _ => None,
    }
}

fn int(d: Option<&Dictionary>, key: &[u8], default: i64) -> i64 {
    d.and_then(|d| d.get(key).ok())
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(default)
}

fn flag(d: Option<&Dictionary>, key: &[u8]) -> bool {
    d.and_then(|d| d.get(key).ok())
        .and_then(|o| o.as_bool().ok())
        .unwrap_or(false)
}

/// Largest picture side accepted, so a damaged size can't ask for gigabytes.
const MAX_SIDE: i64 = 20_000;

/// How a picture's samples turn into colour.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Space {
    /// One grey sample per pixel; `inverted` when /Decode [1 0] makes 0 white.
    Grey {
        inverted: bool,
    },
    Rgb,
    /// One palette index per pixel; the palette as RGB triples.
    Indexed(Vec<u8>),
    /// Not said, or not one of the above: grey or RGB, going by the row length.
    Unknown,
}

/// Follow a reference to the object it names.
fn resolve<'a>(doc: &'a lopdf::Document, o: &'a Object) -> Option<&'a Object> {
    match o {
        Object::Reference(id) => doc.get_object(*id).ok(),
        other => Some(other),
    }
}

/// The picture's colour space, or `None` for one that can't be shown as a PNG.
fn colour_space(doc: &lopdf::Document, dict: &Dictionary) -> Option<Space> {
    let Some(cs) = dict.get(b"ColorSpace").ok().and_then(|o| resolve(doc, o)) else {
        return Some(Space::Unknown);
    };
    let inverted = dict
        .get(b"Decode")
        .ok()
        .and_then(|o| resolve(doc, o))
        .and_then(|o| o.as_array().ok())
        .and_then(|a| Some((a.first()?.as_float().ok()?, a.get(1)?.as_float().ok()?)))
        .is_some_and(|(lo, hi)| lo > hi);
    let (family, args): (&[u8], &[Object]) = match cs {
        Object::Name(n) => (n, &[]),
        Object::Array(a) => match a.split_first() {
            Some((Object::Name(n), rest)) => (n, rest),
            _ => return Some(Space::Unknown),
        },
        _ => return Some(Space::Unknown),
    };
    Some(match family {
        b"DeviceGray" | b"CalGray" | b"G" => Space::Grey { inverted },
        b"DeviceRGB" | b"CalRGB" | b"RGB" => Space::Rgb,
        b"ICCBased" => {
            let n = args
                .first()
                .and_then(|o| resolve(doc, o))
                .and_then(|o| o.as_stream().ok())
                .and_then(|st| st.dict.get(b"N").ok()?.as_i64().ok());
            match n {
                Some(1) => Space::Grey { inverted },
                Some(3) => Space::Rgb,
                _ => Space::Unknown,
            }
        }
        b"Indexed" | b"I" => Space::Indexed(palette(doc, args)?),
        _ => Space::Unknown,
    })
}

/// An /Indexed colour space's palette as RGB triples: `[base hival lookup]`.
fn palette(doc: &lopdf::Document, args: &[Object]) -> Option<Vec<u8>> {
    let base = resolve(doc, args.first()?)?;
    let base = match base {
        Object::Array(a) => a.first()?.as_name().ok()?,
        other => other.as_name().ok()?,
    };
    let comps = match base {
        b"DeviceRGB" | b"CalRGB" | b"RGB" => 3,
        b"DeviceGray" | b"CalGray" | b"G" => 1,
        _ => return None,
    };
    let hival = resolve(doc, args.get(1)?)?.as_i64().ok()?;
    if !(0..=255).contains(&hival) {
        return None;
    }
    let need = (hival as usize + 1) * comps;
    let lookup = match resolve(doc, args.get(2)?)? {
        Object::String(bytes, _) => bytes.clone(),
        Object::Stream(st) => match st.filters().unwrap_or_default().as_slice() {
            [] => st.content.clone(),
            [f] if f == b"FlateDecode" => inflate_at_most(&st.content, 256 * 3)?,
            _ => return None,
        },
        _ => return None,
    };
    let lookup = lookup.get(..need)?;
    Some(if comps == 3 {
        lookup.to_vec()
    } else {
        lookup.iter().flat_map(|g| [*g, *g, *g]).collect()
    })
}

/// Inflate a zlib stream, giving up once it holds more than `limit` bytes (so a small stream
/// can't unpack into gigabytes) or when it is damaged.
fn inflate_at_most(data: &[u8], limit: usize) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    ZlibDecoder::new(data)
        .take(limit as u64 + 1)
        .read_to_end(&mut out)
        .ok()?;
    (out.len() <= limit).then_some(out)
}

/// Raw grey, RGB or palette pixels squeezed with Flate, rewrapped as a PNG.
fn png_from_flate(
    data: &[u8],
    width: i64,
    height: i64,
    bits: i64,
    parms: Option<&Dictionary>,
    space: &Space,
) -> Option<Vec<u8>> {
    if !(1..=MAX_SIDE).contains(&width) || !(1..=MAX_SIDE).contains(&height) {
        return None;
    }
    if ![1, 2, 4, 8].contains(&bits) {
        return None;
    }
    // PNG predictors (10 and up) already store each row with its filter byte, as PNG does.
    // The TIFF predictor (2) stores each sample as the difference from the one to its left,
    // which for 8-bit samples is PNG's "sub" filter.
    let (predicted, row_filter) = match int(parms, b"Predictor", 1) {
        1 => (false, 0u8),
        2 if bits == 8 => (false, 1),
        p if p >= 10 => (true, 0),
        _ => return None,
    };
    let known = match space {
        Space::Grey { .. } | Space::Indexed(_) => Some(1),
        Space::Rgb => Some(3),
        Space::Unknown => None,
    };
    let per_row_extra = usize::from(predicted);
    let rows = height as usize;
    // The most a picture this size can hold; anything longer is damaged (or a bomb).
    let widest = (width as usize * known.unwrap_or(3) * bits as usize).div_ceil(8);
    let raw = inflate_at_most(data, rows * (widest + per_row_extra))?;
    if raw.is_empty() || raw.len() % rows != 0 {
        return None;
    }
    let row_len = (raw.len() / rows).checked_sub(per_row_extra)?;
    // How many colour components a row's length implies: grey (1) or RGB (3).
    let colours = (1..=4)
        .find(|c| (width as usize * *c * bits as usize).div_ceil(8) == row_len)
        .filter(|c| known.map_or(*c == 1 || *c == 3, |k| k == *c))
        .filter(|c| *c == 1 || bits == 8)?;
    let idat = if predicted {
        raw
    } else {
        let mut rows_with_filter = Vec::with_capacity(raw.len() + rows);
        for r in raw.chunks(row_len) {
            rows_with_filter.push(row_filter);
            rows_with_filter.extend_from_slice(r);
        }
        rows_with_filter
    };
    let mut z = ZlibEncoder::new(Vec::new(), Compression::fast());
    z.write_all(&idat).ok()?;
    let idat = z.finish().ok()?;

    // Every index the samples can hold gets a palette entry, so none is out of range.
    let entries = 1usize << bits;
    let plte = match space {
        Space::Indexed(p) => {
            let mut p = p.clone();
            p.resize(entries * 3, 0);
            Some(p)
        }
        Space::Grey { inverted: true } => Some(
            (0..entries)
                .flat_map(|i| {
                    let g = (255 - i * 255 / (entries - 1)) as u8;
                    [g, g, g]
                })
                .collect(),
        ),
        _ => None,
    };
    let colour_type = match (&plte, colours) {
        (Some(_), _) => 3,
        (None, 1) => 0,
        (None, _) => 2,
    };
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(width as u32).to_be_bytes());
    ihdr.extend_from_slice(&(height as u32).to_be_bytes());
    ihdr.extend_from_slice(&[bits as u8, colour_type, 0, 0, 0]);
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut png, b"IHDR", &ihdr);
    if let Some(p) = &plte {
        chunk(&mut png, b"PLTE", p);
    }
    chunk(&mut png, b"IDAT", &idat);
    chunk(&mut png, b"IEND", &[]);
    Some(png)
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut crc = Crc::new();
    crc.update(kind);
    crc.update(data);
    out.extend_from_slice(&crc.sum().to_be_bytes());
}

/// Fax-coded black-and-white pixels, wrapped as a one-strip TIFF.
fn tiff_from_ccitt(
    data: &[u8],
    width: i64,
    height: i64,
    parms: Option<&Dictionary>,
) -> Option<Vec<u8>> {
    let columns = int(parms, b"Columns", 1728);
    let rows = match int(parms, b"Rows", 0) {
        0 => height,
        r => r,
    };
    let (columns, rows) = if columns > 0 {
        (columns, rows)
    } else {
        (width, rows)
    };
    if !(1..=MAX_SIDE).contains(&columns) || !(1..=MAX_SIDE).contains(&rows) || data.is_empty() {
        return None;
    }
    let k = int(parms, b"K", 0);
    // K < 0 is Group 4; K = 0 is one-dimensional Group 3; K > 0 is two-dimensional Group 3.
    let (compression, t4_options) = match k {
        k if k < 0 => (4u32, None),
        0 => (3, Some(0u32)),
        _ => (3, Some(1)),
    };
    // PDF's default reads a 0 bit as black; TIFF's "white is zero" shows the code the same way.
    let photometric = u32::from(flag(parms, b"BlackIs1"));

    // (tag, type, value): type 3 is SHORT, 4 is LONG. Tags must be in ascending order.
    let mut entries: Vec<(u16, u16, u32)> = vec![
        (256, 4, columns as u32),
        (257, 4, rows as u32),
        (258, 3, 1),
        (259, 3, compression),
        (262, 3, photometric),
        (273, 4, 0), // strip offset, filled in below
        (277, 3, 1),
        (278, 4, rows as u32),
        (279, 4, data.len() as u32),
    ];
    if let Some(o) = t4_options {
        entries.push((292, 4, o));
    }
    let ifd_len = 2 + entries.len() * 12 + 4;
    let data_at = (8 + ifd_len) as u32;
    for e in entries.iter_mut().filter(|e| e.0 == 273) {
        e.2 = data_at;
    }
    let mut tiff = b"II*\0".to_vec();
    tiff.extend_from_slice(&8u32.to_le_bytes());
    tiff.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    for (tag, kind, value) in &entries {
        tiff.extend_from_slice(&tag.to_le_bytes());
        tiff.extend_from_slice(&kind.to_le_bytes());
        tiff.extend_from_slice(&1u32.to_le_bytes());
        if *kind == 3 {
            tiff.extend_from_slice(&(*value as u16).to_le_bytes());
            tiff.extend_from_slice(&[0, 0]);
        } else {
            tiff.extend_from_slice(&value.to_le_bytes());
        }
    }
    tiff.extend_from_slice(&0u32.to_le_bytes());
    tiff.extend_from_slice(data);
    Some(tiff)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::{dictionary, Document, Stream};

    fn pdf_with(images: Vec<Dictionary>, data: Vec<Vec<u8>>) -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let mut xobjects = Dictionary::new();
        for (i, (dict, bytes)) in images.into_iter().zip(data).enumerate() {
            let id = doc.add_object(Stream::new(dict, bytes));
            xobjects.set(format!("Im{i}"), Object::Reference(id));
        }
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 100.into(), 100.into()],
            "Resources" => dictionary! { "XObject" => xobjects },
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages", "Kids" => vec![page_id.into()], "Count" => 1,
            }),
        );
        let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        doc.trailer.set("Root", catalog);
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    fn image(filter: &str, colour: &str, w: i64, h: i64, bits: i64) -> Dictionary {
        dictionary! {
            "Type" => "XObject", "Subtype" => "Image", "Width" => w, "Height" => h,
            "ColorSpace" => colour, "BitsPerComponent" => bits, "Filter" => filter,
        }
    }

    fn zlib(data: &[u8]) -> Vec<u8> {
        let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
        z.write_all(data).unwrap();
        z.finish().unwrap()
    }

    fn unpng(png: &[u8]) -> (u32, u32, u8, u8, Vec<u8>) {
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        let mut at = 8;
        let (mut w, mut h, mut bits, mut colour, mut idat) = (0, 0, 0, 0, Vec::new());
        while at < png.len() {
            let len = u32::from_be_bytes(png[at..at + 4].try_into().unwrap()) as usize;
            let kind = &png[at + 4..at + 8];
            let body = &png[at + 8..at + 8 + len];
            let mut crc = Crc::new();
            crc.update(kind);
            crc.update(body);
            let want = u32::from_be_bytes(png[at + 8 + len..at + 12 + len].try_into().unwrap());
            assert_eq!(
                crc.sum(),
                want,
                "bad CRC on {:?}",
                std::str::from_utf8(kind)
            );
            match kind {
                b"IHDR" => {
                    w = u32::from_be_bytes(body[0..4].try_into().unwrap());
                    h = u32::from_be_bytes(body[4..8].try_into().unwrap());
                    bits = body[8];
                    colour = body[9];
                }
                b"IDAT" => idat.extend_from_slice(body),
                _ => {}
            }
            at += 12 + len;
        }
        let mut raw = Vec::new();
        ZlibDecoder::new(idat.as_slice())
            .read_to_end(&mut raw)
            .unwrap();
        (w, h, bits, colour, raw)
    }

    #[test]
    fn flate_grey_pixels_become_a_valid_png_with_the_same_rows() {
        let pixels = vec![0, 255, 128, 7, 9, 10];
        let pdf = pdf_with(
            vec![image("FlateDecode", "DeviceGray", 3, 2, 8)],
            vec![zlib(&pixels)],
        );
        let pics = page_pictures(&pdf);
        assert_eq!(pics.len(), 1);
        let (w, h, bits, colour, raw) = unpng(&pics[0]);
        assert_eq!((w, h, bits, colour), (3, 2, 8, 0));
        // Each row gains PNG's "no filter" byte.
        assert_eq!(raw, vec![0, 0, 255, 128, 0, 7, 9, 10]);
    }

    #[test]
    fn flate_rgb_and_one_bit_scans_become_pngs() {
        let rgb = vec![1, 2, 3, 4, 5, 6];
        let one_bit = vec![0b1010_0000, 0b0101_0000];
        let pdf = pdf_with(
            vec![
                image("FlateDecode", "DeviceRGB", 2, 1, 8),
                image("FlateDecode", "DeviceGray", 4, 2, 1),
            ],
            vec![zlib(&rgb), zlib(&one_bit)],
        );
        let pics = page_pictures(&pdf);
        assert_eq!(pics.len(), 2);
        let (_, _, bits, colour, raw) = unpng(&pics[0]);
        assert_eq!((bits, colour, raw), (8, 2, vec![0, 1, 2, 3, 4, 5, 6]));
        let (w, h, bits, colour, raw) = unpng(&pics[1]);
        assert_eq!((w, h, bits, colour), (4, 2, 1, 0));
        assert_eq!(raw, vec![0, 0b1010_0000, 0, 0b0101_0000]);
    }

    #[test]
    fn rows_already_predicted_for_png_are_kept_as_they_are() {
        // Filter byte 1 ("sub") in front of each row, as a PDF writer with Predictor 15 stores.
        let rows = vec![1, 10, 5, 1, 20, 1];
        let mut dict = image("FlateDecode", "DeviceGray", 2, 2, 8);
        dict.set(
            "DecodeParms",
            dictionary! { "Predictor" => 15, "Columns" => 2 },
        );
        let pics = page_pictures(&pdf_with(vec![dict], vec![zlib(&rows)]));
        let (_, _, _, _, raw) = unpng(&pics[0]);
        assert_eq!(raw, rows);
    }

    /// The palette (PLTE) of a PNG, if it has one.
    fn plte(png: &[u8]) -> Option<Vec<u8>> {
        let mut at = 8;
        while at < png.len() {
            let len = u32::from_be_bytes(png[at..at + 4].try_into().unwrap()) as usize;
            if &png[at + 4..at + 8] == b"PLTE" {
                return Some(png[at + 8..at + 8 + len].to_vec());
            }
            at += 12 + len;
        }
        None
    }

    #[test]
    fn more_pixels_than_the_picture_holds_are_refused() {
        // A 3x2 grey picture holds 6 bytes; 18 would be read as RGB, and a huge stream would be
        // inflated in full before being looked at.
        let pdf = pdf_with(
            vec![
                image("FlateDecode", "DeviceGray", 3, 2, 8),
                image("FlateDecode", "DeviceGray", 3, 2, 8),
            ],
            vec![zlib(&[7; 18]), zlib(&vec![0; 5_000_000])],
        );
        assert!(page_pictures(&pdf).is_empty());
    }

    #[test]
    fn inflating_stops_just_past_the_limit() {
        let z = zlib(&vec![0; 1_000_000]);
        assert_eq!(
            inflate_at_most(&z, 1_000_000).map(|v| v.len()),
            Some(1_000_000)
        );
        assert_eq!(inflate_at_most(&z, 999_999), None);
        assert_eq!(inflate_at_most(&z[..10], 100), None, "a damaged stream");
    }

    #[test]
    fn an_inverted_grey_scan_keeps_its_ink_dark() {
        let mut dict = image("FlateDecode", "DeviceGray", 2, 1, 8);
        dict.set("Decode", vec![1.into(), 0.into()]);
        let pics = page_pictures(&pdf_with(vec![dict], vec![zlib(&[0, 255])]));
        assert_eq!(pics.len(), 1);
        let (_, _, bits, colour, raw) = unpng(&pics[0]);
        assert_eq!((bits, colour, raw), (8, 3, vec![0, 0, 255]));
        let p = plte(&pics[0]).unwrap();
        assert_eq!(p.len(), 256 * 3);
        assert_eq!((&p[..3], &p[765..]), (&[255, 255, 255][..], &[0, 0, 0][..]));
    }

    #[test]
    fn indexed_colour_uses_its_palette() {
        let mut dict = image("FlateDecode", "DeviceGray", 2, 1, 8);
        let lookup = vec![0xFF, 0, 0, 0, 0xFF, 0];
        dict.set(
            "ColorSpace",
            vec![
                Object::Name(b"Indexed".to_vec()),
                Object::Name(b"DeviceRGB".to_vec()),
                1.into(),
                Object::String(lookup.clone(), lopdf::StringFormat::Hexadecimal),
            ],
        );
        let pics = page_pictures(&pdf_with(vec![dict], vec![zlib(&[1, 0])]));
        assert_eq!(pics.len(), 1);
        let (_, _, bits, colour, raw) = unpng(&pics[0]);
        assert_eq!((bits, colour, raw), (8, 3, vec![0, 1, 0]));
        // Padded with black to one entry per possible index.
        let p = plte(&pics[0]).unwrap();
        assert_eq!((&p[..6], p.len()), (lookup.as_slice(), 256 * 3));
    }

    #[test]
    fn tiff_predicted_rows_are_undone_by_png_sub_filters() {
        // Predictor 2 stores each byte as the difference from the one to its left: PNG's "sub"
        // filter for 8-bit samples.
        let rows = vec![10, 5, 1, 20, 1, 1];
        let mut dict = image("FlateDecode", "DeviceGray", 3, 2, 8);
        dict.set(
            "DecodeParms",
            dictionary! { "Predictor" => 2, "Columns" => 3 },
        );
        let pics = page_pictures(&pdf_with(vec![dict], vec![zlib(&rows)]));
        let (_, _, _, _, raw) = unpng(&pics[0]);
        assert_eq!(raw, vec![1, 10, 5, 1, 1, 20, 1, 1]);
        // For fewer bits a sample isn't a byte, so PNG can't undo it.
        let mut dict = image("FlateDecode", "DeviceGray", 8, 1, 1);
        dict.set("DecodeParms", dictionary! { "Predictor" => 2 });
        assert!(page_pictures(&pdf_with(vec![dict], vec![zlib(&[0x0F])])).is_empty());
    }

    #[test]
    fn fax_coded_scans_become_a_tiff_around_the_same_code() {
        let code = vec![0x26, 0xA0, 0x11, 0x00];
        let mut dict = image("CCITTFaxDecode", "DeviceGray", 1700, 2200, 1);
        dict.set(
            "DecodeParms",
            dictionary! { "K" => -1, "Columns" => 1700, "Rows" => 2200 },
        );
        let pics = page_pictures(&pdf_with(vec![dict], vec![code.clone()]));
        assert_eq!(pics.len(), 1);
        let t = &pics[0];
        assert!(t.starts_with(b"II*\0"));
        let n = u16::from_le_bytes([t[8], t[9]]) as usize;
        let mut tags = std::collections::HashMap::new();
        let mut last = 0;
        for i in 0..n {
            let e = &t[10 + i * 12..22 + i * 12];
            let tag = u16::from_le_bytes([e[0], e[1]]);
            assert!(tag > last, "tags in order");
            last = tag;
            let kind = u16::from_le_bytes([e[2], e[3]]);
            let v = if kind == 3 {
                u16::from_le_bytes([e[8], e[9]]) as u32
            } else {
                u32::from_le_bytes([e[8], e[9], e[10], e[11]])
            };
            tags.insert(tag, v);
        }
        assert_eq!(tags[&256], 1700);
        assert_eq!(tags[&257], 2200);
        assert_eq!(tags[&259], 4, "Group 4");
        assert_eq!(tags[&279] as usize, code.len());
        let at = tags[&273] as usize;
        assert_eq!(&t[at..at + code.len()], code.as_slice());
    }

    #[test]
    fn damaged_or_unknown_pictures_are_skipped() {
        let pdf = pdf_with(
            vec![
                image("FlateDecode", "DeviceGray", 3, 2, 8),
                image("JPXDecode", "DeviceRGB", 2, 2, 8),
                image("FlateDecode", "DeviceGray", 0, 2, 8),
            ],
            vec![vec![1, 2, 3], vec![1, 2, 3], zlib(&[1, 2])],
        );
        assert!(page_pictures(&pdf).is_empty());
        assert!(page_pictures(b"not a pdf").is_empty());
    }
}
