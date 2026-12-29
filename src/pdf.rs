//! Native PDF operations. Page contents stay vector unless the user explicitly
//! asks for a raster conversion or applies a permanent redaction.
use anyhow::{Context, Result, bail, ensure};
use image::{DynamicImage, GenericImageView, ImageReader};
use lopdf::{Bookmark, Dictionary, Document, Object, ObjectId, Stream, dictionary};
use serde_json::Value;
use std::{fmt::Write, io::Cursor, path::Path};

fn new_doc() -> (Document, ObjectId) {
    let mut d = Document::with_version("1.7");
    let pages = d.new_object_id();
    let root = d.add_object(dictionary! {"Type"=>"Catalog","Pages"=>pages});
    d.trailer.set("Root", root);
    (d, pages)
}
fn page(
    d: &mut Document,
    parent: ObjectId,
    w: f32,
    h: f32,
    res: Dictionary,
    content: String,
) -> Object {
    let c = d.add_object(Stream::new(dictionary! {}, content.into_bytes()));
    d.add_object(dictionary!{"Type"=>"Page","Parent"=>parent,"MediaBox"=>vec![0.into(),0.into(),w.into(),h.into()],"Resources"=>res,"Contents"=>c}).into()
}
fn pages(d: &mut Document, parent: ObjectId, kids: Vec<Object>) {
    d.set_object(
        parent,
        dictionary! {"Type"=>"Pages","Count"=>kids.len() as i64,"Kids"=>kids},
    );
}
fn font(name: &str) -> Dictionary {
    dictionary! {"Type"=>"Font","Subtype"=>"Type1","BaseFont"=>name,"Encoding"=>"WinAnsiEncoding"}
}
fn encode(d: &mut Document) -> Result<Vec<u8>> {
    d.prune_objects();
    d.compress();
    let mut bytes = Vec::new();
    d.save_to(&mut bytes)?;
    Ok(bytes)
}
pub fn sample(name: &str) -> Result<Vec<u8>> {
    let (mut d, parent) = new_doc();
    let mut kids = Vec::new();
    let res = dictionary! {"Font"=>dictionary!{"F"=>font("Helvetica"),"B"=>font("Helvetica-Bold")}};
    let dark = "0.07 0.105 0.18";
    let mut c = String::new();
    let report = name.starts_with("Quarterly");
    if report {
        write!(
            c,
            r#"0.14 0.32 0.94 rg 44 734 8 13 re 55 734 8 21 re 66 734 8 29 re f
{dark} rg BT /B 20 Tf 83 737 Td (Acme Labs) Tj ET
BT /B 17 Tf 482 737 Td (Q3  2025) Tj ET
BT /B 51 Tf -1 Tc 42 657 Td (Quarterly Report) Tj ET
0.38 0.43 0.5 rg BT /F 19 Tf 0 Tc 44 619 Td (Business performance and key metrics) Tj ET
0.88 0.90 0.95 RG 1 w "#
        )?;
        for y in [390, 432, 474, 516, 558] {
            write!(c, "44 {y} m 562 {y} l S ")?;
        }
        for (i, h) in [59, 78, 64, 96, 109, 86, 129, 111, 150, 137, 172, 186]
            .iter()
            .enumerate()
        {
            let x = i * 44 + 46;
            write!(
                c,
                "0.69 0.79 1 rg {x} 390 15 {} re f 0.18 0.39 0.99 rg {} 390 15 {h} re f ",
                h * 3 / 4,
                x + 16
            )?;
        }
        write!(
            c,
            "{dark} rg BT /B 28 Tf 44 308 Td (Revenue grew 24% year over year) Tj ET BT /F 18 Tf 44 265 Td (Renewals led growth for the third quarter. Our next priority) Tj 0 -26 Td (is helping more new teams launch a project in their first week.) Tj ET"
        )?;
    } else {
        write!(
            c,
            r#"1 0.957 0.858 rg 0 0 612 792 re f
0.1 0.08 0.065 rg BT /B 24 Tf 38 735 Td (Forma) Tj ET
BT /F 16 Tf 484 738 Td (Vol. 01) Tj ET
BT /B 70 Tf -3 Tc 34 623 Td (Brand) Tj 0 -65 Td (Guidelines) Tj ET
BT /F 18 Tf 0 Tc 38 483 Td (Identity system     /     2025) Tj ET
q 1 0 0 1 501 343 cm 0.99 0.295 0.105 rg "#
        )?;
        for _ in 0..14 {
            write!(
                c,
                "0 0 m -140 315 140 315 0 0 c f 0.900969 0.433884 -0.433884 0.900969 0 0 cm "
            )?;
        }
        c.push('Q');
    }
    kids.push(page(&mut d, parent, 612., 792., res.clone(), c));
    let rows = if report {
        [
            (
                "Growth by region",
                "North America",
                "Europe",
                "Asia Pacific",
                "$2.8M",
                "$1.9M",
                "$1.2M",
            ),
            (
                "Customer experience",
                "Active teams",
                "New workspaces",
                "Retention",
                "6,820",
                "1,200",
                "96%",
            ),
        ]
    } else {
        [
            (
                "Color palette",
                "Tangerine",
                "Charcoal",
                "Vanilla",
                "#FC4B1B",
                "#191411",
                "#FFF4DB",
            ),
            (
                "Typography",
                "Heading",
                "Body",
                "Caption",
                "Bold 48",
                "Regular 18",
                "Regular 14",
            ),
        ]
    };
    for (i, (title, a, b, c, x, y, z)) in rows.iter().enumerate() {
        let mut s = format!(
            "{dark} rg BT /B 17 Tf 46 730 Td ({name}   /   0{}) Tj ET BT /B 42 Tf 46 624 Td ({title}) Tj ET ",
            i + 2
        );
        for (j, (k, v)) in [(a, x), (b, y), (c, z)].iter().enumerate() {
            let y = 510 - j * 80;
            write!(
                s,
                "0.8 0.83 0.88 RG 46 {} m 566 {} l S BT /F 21 Tf 46 {y} Td ({k}) Tj ET BT /B 21 Tf 402 {y} Td ({v}) Tj ET ",
                y + 44,
                y + 44
            )?;
        }
        kids.push(page(&mut d, parent, 612., 792., res.clone(), s));
    }
    pages(&mut d, parent, kids);
    encode(&mut d)
}
fn read_image(bytes: &[u8]) -> Result<DynamicImage> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let mut limit = image::Limits::default();
    limit.max_alloc = Some(320_000_000);
    reader.limits(limit);
    Ok(reader.decode()?)
}
fn image_object(d: &mut Document, img: &DynamicImage) -> ObjectId {
    let (w, h) = img.dimensions();
    let mut dict = dictionary! {"Type"=>"XObject","Subtype"=>"Image","ColorSpace"=>"DeviceRGB","Width"=>w as i64,"Height"=>h as i64,"BitsPerComponent"=>8};
    if img.color().has_alpha() {
        let a: Vec<_> = img.to_rgba8().pixels().map(|p| p[3]).collect();
        if a.iter().any(|v| *v != 255) {
            let mut mask = dict.clone();
            mask.set("ColorSpace", "DeviceGray");
            dict.set("SMask", compressed_image(d, mask, a));
        }
    }
    compressed_image(d, dict, img.to_rgb8().into_raw())
}
fn compressed_image(d: &mut Document, dict: Dictionary, bytes: Vec<u8>) -> ObjectId {
    // Compress each image while it is current, before decoding the next page.
    let mut stream = Stream::new(dict, bytes);
    let _ = stream.compress();
    d.add_object(stream)
}
pub fn images(data: &[Vec<u8>], size: &str, dimensions: &Value) -> Result<Vec<u8>> {
    image_pages(data.iter().map(|bytes| read_image(bytes)), size, dimensions)
}
pub fn image_pages(
    data: impl IntoIterator<Item = Result<DynamicImage>>,
    size: &str,
    dimensions: &Value,
) -> Result<Vec<u8>> {
    let (mut d, parent) = new_doc();
    let mut kids = vec![];
    for (idx, entry) in data.into_iter().enumerate() {
        let im = entry?;
        let obj = image_object(&mut d, &im);
        let (iw, ih) = (im.width() as f32, im.height() as f32);
        let (w, h) = match size {
            "a4" => (595., 842.),
            "letter" => (612., 792.),
            _ => (iw * 0.75, ih * 0.75),
        };
        let (w, h) = if let Some(boxes) = dimensions.as_array() {
            let rect = boxes.get(idx).context("Missing output dimensions")?;
            let w = rect[0].as_f64().unwrap_or_default() as f32;
            let h = rect[1].as_f64().unwrap_or_default() as f32;
            ensure!(
                w > 0. && h > 0. && w <= 14400. && h <= 14400.,
                "Invalid page size"
            );
            (w, h)
        } else {
            (w, h)
        };
        let scale = (w / iw).min(h / ih);
        let (x, y) = (iw * scale, ih * scale);
        kids.push(page(
            &mut d,
            parent,
            w,
            h,
            dictionary! {"XObject"=>dictionary!{"Im"=>obj}},
            format!(
                "q {x} 0 0 {y} {} {} cm /Im Do Q",
                (w - x) / 2.,
                (h - y) / 2.
            ),
        ));
    }
    pages(&mut d, parent, kids);
    encode(&mut d)
}
pub(crate) fn inherit<'a>(d: &'a Document, mut id: ObjectId, key: &[u8]) -> Option<&'a Object> {
    for _ in 0..64 {
        let obj = d.get_dictionary(id).ok()?;
        if let Ok(v) = obj.get(key) {
            return d.dereference(v).ok().map(|(_, v)| v);
        }
        id = obj.get(b"Parent").ok()?.as_reference().ok()?;
    }
    None
}
pub(crate) fn bounds(d: &Document, p: ObjectId) -> Result<[f32; 4]> {
    let rect = inherit(d, p, b"CropBox")
        .or_else(|| inherit(d, p, b"MediaBox"))
        .context("Page size missing")?
        .as_array()?;
    ensure!(rect.len() == 4, "Invalid page dimensions");
    Ok([
        rect[0].as_float()?,
        rect[1].as_float()?,
        rect[2].as_float()?,
        rect[3].as_float()?,
    ])
}
fn resources(d: &Document, p: ObjectId) -> Dictionary {
    inherit(d, p, b"Resources")
        .and_then(|v| v.as_dict().ok())
        .cloned()
        .unwrap_or_default()
}
fn add_resource(d: &mut Document, p: ObjectId, kind: &str, key: &str, item: Object) -> Result<()> {
    let mut res = resources(d, p);
    let mut bucket = d
        .get_dict_in_dict(&res, kind.as_bytes())
        .cloned()
        .unwrap_or_default();
    bucket.set(key, item);
    res.set(kind, bucket);
    d.get_dictionary_mut(p)?.set("Resources", res);
    Ok(())
}
fn wrap(d: &mut Document, p: ObjectId, before: &str, after: &str) -> Result<()> {
    let mut streams: Vec<Object> = vec![
        d.add_object(Stream::new(
            dictionary! {},
            format!("{before}\n").into_bytes(),
        ))
        .into(),
    ];
    streams.extend(d.get_page_contents(p).into_iter().map(Object::Reference));
    streams.push(
        d.add_object(Stream::new(
            dictionary! {},
            format!("\n{after}\n").into_bytes(),
        ))
        .into(),
    );
    d.get_dictionary_mut(p)?.set("Contents", streams);
    Ok(())
}
fn escape(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('(', "\\(")
        .replace(')', "\\)")
}
fn number(opt: &Value, key: &str, default: f32) -> f32 {
    opt[key].as_f64().map(|v| v as f32).unwrap_or(default)
}
fn string<'a>(opt: &'a Value, key: &str, default: &'a str) -> &'a str {
    opt[key].as_str().unwrap_or(default)
}
pub fn load(input: &Path) -> Result<Document> {
    let d = Document::load(input).context("Could not read PDF. Try Repair PDF first.")?;
    ensure!(!d.is_encrypted(), "Unlock this document before editing it.");
    Ok(d)
}
pub fn edit(input: &Path, action: &str, opt: &Value, overlays: &[Vec<u8>]) -> Result<Vec<u8>> {
    edit_document(load(input)?, action, opt, overlays)
}
pub fn edit_document(
    mut d: Document,
    action: &str,
    opt: &Value,
    overlays: &[Vec<u8>],
) -> Result<Vec<u8>> {
    let list = d.get_pages();
    let count = list.len();
    ensure!(count > 0, "The PDF has no pages.");
    match action {
        "metadata" => {
            let mut info = Dictionary::new();
            for k in ["Title", "Author", "Subject", "Keywords"] {
                let val = string(opt, k, "");
                if !val.is_empty() {
                    info.set(k, lopdf::text_string(val));
                }
            }
            let id = d.add_object(info);
            d.trailer.set("Info", id);
            d.catalog_mut()?.remove(b"Metadata");
        }
        "bookmarks" => {
            for line in string(opt, "text", "")
                .lines()
                .filter(|l| !l.trim().is_empty())
            {
                let (n, title) = line
                    .trim()
                    .split_once(' ')
                    .context("Enter a page number and a title per line.")?;
                let p = list
                    .get(&n.parse::<u32>()?)
                    .context("Bookmark page not found")?;
                d.add_bookmark(Bookmark::new(title.into(), [0., 0., 0.], 0, *p), None);
            }
            d.catalog_mut()?.remove(b"Outlines");
            if let Some(id) = d.build_outline() {
                d.catalog_mut()?.set("Outlines", id);
            }
        }
        "sanitize" | "removeAnnotations" | "removeImages" | "unlockForms" | "removeSignatures" => {
            if action == "sanitize" {
                d.trailer.remove(b"Info");
            }
            for item in d.objects.values_mut() {
                let dict = match item {
                    Object::Dictionary(x) => x,
                    Object::Stream(s) => {
                        if action == "removeImages"
                            && s.dict.get(b"Subtype").and_then(Object::as_name).ok()
                                == Some(b"Image")
                        {
                            *s = Stream::new(
                                dictionary! {"Type"=>"XObject","Subtype"=>"Form","BBox"=>vec![0.into(),0.into(),1.into(),1.into()]},
                                vec![],
                            );
                        }
                        &mut s.dict
                    }
                    _ => continue,
                };
                match action {
                    "sanitize" => {
                        for key in [
                            "AA",
                            "A",
                            "JS",
                            "JavaScript",
                            "OpenAction",
                            "EmbeddedFiles",
                            "EF",
                            "Metadata",
                            "PieceInfo",
                            "RichMediaContent",
                            "AcroForm",
                            "Annots",
                            "AF",
                            "XFA",
                        ] {
                            dict.remove(key.as_bytes());
                        }
                    }
                    "removeAnnotations" => {
                        dict.remove(b"Annots");
                    }
                    "unlockForms" => {
                        if let Ok(n) = dict.get(b"Ff").and_then(Object::as_i64) {
                            dict.set("Ff", n & !1);
                        }
                    }
                    "removeSignatures" => {
                        if dict.get(b"FT").and_then(Object::as_name).ok() == Some(b"Sig") {
                            dict.remove(b"V");
                            dict.remove(b"AP");
                        }
                        dict.remove(b"Perms");
                        dict.remove(b"SigFlags");
                    }
                    _ => {}
                }
            }
        }
        "layout" | "booklet" | "single" => layout(&mut d, action, opt)?,
        "portfolio" => {
            d.catalog_mut()?
                .set("Collection", dictionary! {"Type"=>"Collection","View"=>"D"});
        }
        _ => {
            for (i, p) in list {
                let [x, y, x2, y2] = bounds(&d, p)?;
                let (w, h) = (x2 - x, y2 - y);
                match action {
                    "crop" => {
                        let v = number(opt, "margin", 18.).clamp(0., 1000.);
                        ensure!(
                            w > v * 2. && h > v * 2.,
                            "The crop margin is larger than the page."
                        );
                        d.get_dictionary_mut(p)?.set(
                            "CropBox",
                            vec![
                                (x + v).into(),
                                (y + v).into(),
                                (x2 - v).into(),
                                (y2 - v).into(),
                            ],
                        );
                    }
                    "scale" => {
                        let s = number(opt, "scale", 90.).clamp(5., 500.) / 100.;
                        wrap(
                            &mut d,
                            p,
                            &format!(
                                "q {s} 0 0 {s} {} {} cm",
                                (x + w * 0.5) * (1. - s),
                                (y + h * 0.5) * (1. - s)
                            ),
                            "Q",
                        )?;
                    }
                    "watermark" | "stamp" | "numbers" => {
                        let (text, size, cmd) = match action {
                            "numbers" => {
                                let n = number(opt, "start", 1.) as i64 + i as i64 - 1;
                                let line = string(opt, "text", "Page {n} of {total}")
                                    .replace("{n}", &n.to_string())
                                    .replace("{total}", &count.to_string());
                                let a = x + w * 0.5 - line.len() as f32 * 3.;
                                (line, 12.0, format!("0.25 g 1 0 0 1 {a} {} cm", y + 22.))
                            }
                            "stamp" => {
                                let line = string(opt, "text", "APPROVED").to_owned();
                                let a = x2 - 45. - line.len() as f32 * 13.;
                                (
                                    line,
                                    20.0,
                                    format!("0.77 0.14 0.12 rg 1 0 0 1 {a} {} cm", y2 - 55.),
                                )
                            }
                            _ => {
                                let line = string(opt, "text", "DRAFT").to_owned();
                                let s = (w * 1.25 / (line.len().max(1) as f32)).min(82.);
                                let shift = line.len() as f32 * s * 0.22;
                                let alpha = number(opt, "opacity", 25.).clamp(1., 100.) / 100.;
                                add_resource(
                                    &mut d,
                                    p,
                                    "ExtGState",
                                    "JRalpha",
                                    dictionary! {"ca"=>alpha}.into(),
                                )?;
                                (
                                    line,
                                    s,
                                    format!(
                                        "0.32 0.36 0.48 rg /JRalpha gs 0.80 0.60 -0.60 0.80 {} {} cm",
                                        x + w / 2. - shift,
                                        y + h / 2. - shift * 0.85
                                    ),
                                )
                            }
                        };
                        ensure!(text.is_ascii(), "For non-Latin text use the PDF editor.");
                        add_resource(&mut d, p, "Font", "JRfont", font("Helvetica-Bold").into())?;
                        wrap(
                            &mut d,
                            p,
                            "q",
                            &format!("Q q {cmd} BT /JRfont {size} Tf ({}) Tj ET Q", escape(&text)),
                        )?;
                    }
                    "annotate" => {
                        if let Some(idx) = opt["layers"][i.to_string()].as_u64() {
                            let img =
                                read_image(overlays.get(idx as usize).context("Missing layer")?)?;
                            let id = image_object(&mut d, &img);
                            let rot = inherit(&d, p, b"Rotate")
                                .and_then(|v| v.as_i64().ok())
                                .unwrap_or(0)
                                .rem_euclid(360);
                            let matrix = match rot {
                                90 => format!("0 {h} -{w} 0 {x2} {y}"),
                                180 => format!("-{w} 0 0 -{h} {x2} {y2}"),
                                270 => format!("0 -{h} {w} 0 {x} {y2}"),
                                _ => format!("{w} 0 0 {h} {x} {y}"),
                            };
                            let key = format!("JRlayer{}", id.0);
                            add_resource(&mut d, p, "XObject", &key, id.into())?;
                            wrap(&mut d, p, "q", &format!("Q q {matrix} cm /{key} Do Q"))?;
                        }
                    }
                    _ => bail!("Unknown PDF operation"),
                }
            }
        }
    }
    encode(&mut d)
}

// Place page streams as reusable Form XObjects to keep text and vectors intact.
fn layout(d: &mut Document, action: &str, opt: &Value) -> Result<()> {
    let mut source = vec![];
    for p in d.get_pages().into_values() {
        let [x, y, x2, y2] = bounds(d, p)?;
        let form = Stream::new(
            dictionary! {"Type"=>"XObject","Subtype"=>"Form","Resources"=>resources(d,p),"BBox"=>vec![x.into(),y.into(),x2.into(),y2.into()]},
            d.get_page_content(p)?,
        );
        source.push(Some((d.add_object(form), x, y, x2 - x, y2 - y)));
    }
    let n = source.len();
    let (cols, rows) = match action {
        "single" => (1, n),
        "booklet" => {
            source.resize(n.next_multiple_of(4), None);
            let len = source.len();
            source = (0..len / 4)
                .flat_map(|i| {
                    [
                        source[len - 1 - 2 * i],
                        source[2 * i],
                        source[2 * i + 1],
                        source[len - 2 - 2 * i],
                    ]
                })
                .collect();
            (2, 1)
        }
        _ => match number(opt, "count", 4.) as i32 {
            2 => (2, 1),
            6 => (3, 2),
            9 => (3, 3),
            _ => (2, 2),
        },
    };
    let (w, h) = if action == "single" {
        let k = (14000. / n as f32).min(842.);
        (k * 0.707, k * n as f32)
    } else if cols > rows {
        (842., 595.)
    } else {
        (595., 842.)
    };
    let (cw, ch) = (w / cols as f32, h / rows as f32);
    let parent = d.new_object_id();
    let mut kids = vec![];
    for group in source.chunks(cols * rows) {
        let mut res = Dictionary::new();
        let mut commands = String::new();
        for (i, slot) in group.iter().enumerate() {
            if let Some((id, x, y, iw, ih)) = slot {
                let s = (cw / iw).min(ch / ih);
                let a = (i % cols) as f32 * cw + (cw - iw * s) / 2. - x * s;
                let b = (rows - 1 - i / cols) as f32 * ch + (ch - ih * s) / 2. - y * s;
                res.set(format!("P{i}"), *id);
                writeln!(commands, "q {s} 0 0 {s} {a} {b} cm /P{i} Do Q")?;
            }
        }
        kids.push(page(
            d,
            parent,
            w,
            h,
            dictionary! {"XObject"=>res},
            commands,
        ));
    }
    pages(d, parent, kids);
    let root = d.add_object(dictionary! {"Type"=>"Catalog","Pages"=>parent});
    d.trailer.set("Root", root);
    Ok(())
}
