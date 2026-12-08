//! Minimal .docx reader: body paragraphs plus tables, keeping the run shading
//! colour the build guides use to colour-code ratings.

use anyhow::{Context, Result};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::io::Read;
use std::path::Path;

/// One line of text with the (first) run-shading fill it carried, if any.
#[derive(Debug, Clone)]
pub struct Line {
    pub text: String,
    pub fill: Option<String>,
}

#[derive(Debug, Default)]
pub struct Doc {
    /// Paragraphs outside tables.
    pub paras: Vec<String>,
    /// tables[table][row][cell] = lines
    pub tables: Vec<Vec<Vec<Vec<Line>>>>,
}

pub fn read(path: &Path) -> Result<Doc> {
    let file = std::fs::File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut zip = zip::ZipArchive::new(file)?;
    let mut xml = String::new();
    zip.by_name("word/document.xml")?.read_to_string(&mut xml)?;

    let mut rd = Reader::from_str(&xml);
    let mut doc = Doc::default();
    let (mut tbl_depth, mut in_t, mut in_rpr) = (0usize, false, false);
    let (mut text, mut fill): (String, Option<String>) = (String::new(), None);
    let (mut rows, mut cells, mut lines): (Vec<Vec<Vec<Line>>>, Vec<Vec<Line>>, Vec<Line>) =
        (Vec::new(), Vec::new(), Vec::new());

    loop {
        match rd.read_event()? {
            Event::Start(e) | Event::Empty(e) => {
                let is_empty_fill = e.local_name().as_ref() == "shd";
                match e.local_name().as_ref() {
                    "tbl" => { tbl_depth += 1; if tbl_depth == 1 { rows.clear(); } }
                    "tr" if tbl_depth == 1 => cells.clear(),
                    "tc" if tbl_depth == 1 => lines.clear(),
                    "p" => { text.clear(); fill = None; }
                    "rPr" => in_rpr = true,
                    "t" => in_t = true,
                    "br" | "tab" => text.push(' '),
                    _ => {}
                }
                if is_empty_fill && in_rpr && fill.is_none() {
                    for a in e.attributes().flatten() {
                        if a.key.local_name().as_ref() == "fill" {
                            let v = a.value.to_lowercase();
                            if v != "auto" { fill = Some(v); }
                        }
                    }
                }
            }
            Event::Text(t) if in_t => text.push_str(&t.into_inner()),
            Event::GeneralRef(r) if in_t => {
                // &amp; etc. arrive as separate events
                match r.into_inner().as_ref() {
                    "amp" => text.push('&'),
                    "lt" => text.push('<'),
                    "gt" => text.push('>'),
                    "quot" => text.push('"'),
                    "apos" => text.push('\''),
                    _ => {}
                }
            }
            Event::End(e) => match e.local_name().as_ref() {
                "t" => in_t = false,
                "rPr" => in_rpr = false,
                "p" => {
                    let t = text.trim().to_string();
                    if tbl_depth >= 1 {
                        if tbl_depth == 1 { lines.push(Line { text: t, fill: fill.take() }); }
                    } else if !t.is_empty() {
                        doc.paras.push(t);
                    }
                }
                "tc" if tbl_depth == 1 => cells.push(std::mem::take(&mut lines)),
                "tr" if tbl_depth == 1 => rows.push(std::mem::take(&mut cells)),
                "tbl" => {
                    tbl_depth = tbl_depth.saturating_sub(1);
                    if tbl_depth == 0 { doc.tables.push(std::mem::take(&mut rows)); }
                }
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(doc)
}

/// Map the guide's shading colours to a rating.
pub fn rating_for_fill(fill: &str) -> &'static str {
    match fill {
        "274e13" => "great",
        "0c343d" => "good",
        "1c4587" => "avg",
        "660000" | "5b0f00" => "bad",
        "7f6000" => "note",
        _ => "",
    }
}
