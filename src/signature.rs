//! Embed a detached OpenSSL PKCS #7 signature in a newly serialized PDF.
//! The certificate bundle is only read from memory.
use anyhow::{Context, Result, ensure};
use lopdf::{Dictionary, Document, Object, StringFormat, dictionary};
use openssl::{
    pkcs7::{Pkcs7, Pkcs7Flags},
    pkcs12::Pkcs12,
    stack::Stack,
};
use std::fmt::Write;

const RESERVE: usize = 32768;
const RANGES: &[u8] = b"[0 1000000000 2000000000 3000000000]";

fn array(doc: &Document, dict: &Dictionary, key: &[u8]) -> Result<Vec<Object>> {
    if !dict.has(key) {
        return Ok(vec![]);
    }
    Ok(doc.dereference(dict.get(key)?)?.1.as_array()?.clone())
}

pub fn sign(input: &[u8], identity: &[u8], password: &str, reason: &str) -> Result<Vec<u8>> {
    ensure!(
        identity.len() <= 4_000_000,
        "The signing certificate file is too large."
    );
    ensure!(!password.contains('\0'), "Invalid password.");
    let bundle = Pkcs12::from_der(identity)
        .context("Choose a PKCS #12 identity (.p12 or .pfx).")?
        .parse2(password)
        .context("Could not unlock the certificate bundle.")?;
    let certificate = bundle.cert.context("Missing signing certificate")?;
    let key = bundle.pkey.context("Missing private key")?;
    let chain = bundle.ca.unwrap_or(Stack::new()?);
    let mut doc = Document::load_mem(input)?;
    ensure!(!doc.is_encrypted(), "Unlock this document before signing.");
    ensure!(
        !doc.objects
            .values()
            .filter_map(|o| o.as_dict().ok())
            .any(|d| d.has(b"ByteRange")),
        "This file already has a signature. Signing a rewritten PDF would invalidate it."
    );
    let page = *doc
        .get_pages()
        .get(&1)
        .context("The PDF has no first page.")?;
    let sig=doc.add_object(dictionary!{
        "Type"=>"Sig", "Filter"=>"Adobe.PPKLite","SubFilter"=>"adbe.pkcs7.detached",
        "Reason"=>lopdf::text_string(reason),
        "ByteRange"=>vec![0.into(),1_000_000_000_i64.into(),2_000_000_000_i64.into(),3_000_000_000_i64.into()],
        "Contents"=>Object::String(vec![0;RESERVE],StringFormat::Hexadecimal)
    });
    let widget=doc.add_object(dictionary!{
        "Type"=>"Annot","Subtype"=>"Widget","FT"=>"Sig","T"=>Object::string_literal("JustRiteSignature"),
        "Rect"=>vec![0.into(),0.into(),0.into(),0.into()],"P"=>page,"F"=>132,"V"=>sig
    });
    let mut annots = array(&doc, doc.get_dictionary(page)?, b"Annots")?;
    annots.push(widget.into());
    doc.get_dictionary_mut(page)?.set("Annots", annots);
    let mut form = doc
        .get_dict_in_dict(doc.catalog()?, b"AcroForm")
        .cloned()
        .unwrap_or_default();
    let mut fields = array(&doc, &form, b"Fields")?;
    fields.push(widget.into());
    form.set("Fields", fields);
    form.set("SigFlags", 3);
    doc.catalog_mut()?.set("AcroForm", form);
    let mut pdf = vec![];
    doc.save_to(&mut pdf)?;

    // Reserve fixed-width slots before signing so the xref offsets do not move.
    let mut positions = pdf
        .windows(RANGES.len())
        .enumerate()
        .filter(|(_, v)| *v == RANGES);
    let (index, _) = positions
        .next()
        .context("Signature placeholder unavailable")?;
    ensure!(
        positions.next().is_none(),
        "Ambiguous signature placeholder."
    );
    let end = index + RANGES.len();
    let marker = b"/Contents<";
    ensure!(
        pdf[end..].starts_with(marker),
        "Unexpected signature format."
    );
    let a = end + marker.len() - 1;
    let b = a + 2 * RESERVE + 2;
    ensure!(
        pdf.get(b - 1) == Some(&b'>') && pdf[a + 1..b - 1].iter().all(|v| *v == b'0'),
        "Invalid signature reservation."
    );
    let ranges = format!("[0 {a:>10} {b:>10} {:>10}]", pdf.len() - b);
    ensure!(
        ranges.len() == RANGES.len(),
        "File too large for signature."
    );
    pdf[index..end].copy_from_slice(ranges.as_bytes());

    let signed_data = [&pdf[..a], &pdf[b..]].concat();
    let signature = Pkcs7::sign(
        &certificate,
        &key,
        &chain,
        &signed_data,
        Pkcs7Flags::DETACHED | Pkcs7Flags::BINARY,
    )?
    .to_der()?;
    ensure!(
        signature.len() <= RESERVE,
        "Certificate chain exceeds the reserved space."
    );
    let mut hex = String::with_capacity(2 * signature.len());
    for b in signature {
        write!(hex, "{b:02X}")?
    }
    pdf[a + 1..a + 1 + hex.len()].copy_from_slice(hex.as_bytes());
    Ok(pdf)
}
