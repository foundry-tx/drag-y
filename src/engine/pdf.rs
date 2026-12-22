//! PDF engine: bookmarks, "Chapter N" heading detection, cutting page ranges out, page thumbnails.

use std::path::Path;
use std::sync::OnceLock;

use anyhow::{Context, Result, bail};
use mupdf::pdf::{PageRange, PdfDocument, PdfWriteOptions};
use mupdf::text_page::TextBlockContent;
use mupdf::{Colorspace, Document, Matrix, Outline, TextPageFlags};
use regex::Regex;

use super::{Chapter, TocEntry, path_str, validate};

/// The bookmark tree of a file that must really be a PDF.
pub fn outlines(doc: &Document) -> Result<Vec<Outline>> {
    if !doc.is_pdf() {
        bail!("This file has a .pdf name but is not a PDF.");
    }
    Ok(doc.outlines()?)
}

pub fn flatten_outlines(outlines: &[Outline], level: u32, out: &mut Vec<TocEntry>) {
    for outline in outlines {
        if let Some(dest) = &outline.dest {
            out.push(TocEntry {
                level,
                title: outline.title.clone(),
                page: dest.loc.page_number + 1,
            });
        }
        flatten_outlines(&outline.down, level + 1, out);
    }
}

fn heading_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(concat!(
            r"(?i)^\s*(chapter|part)\s+([0-9]+|[ivxlcdm]+|one|two|three|four|five|six|seven|eight|nine|ten|",
            r"eleven|twelve|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|nineteen|twenty)\b",
            r"[\s:.\-–—]*(.*)$"
        ))
        .expect("heading regex is valid")
    })
}

/// Decide whether a page opens a chapter, from its first lines (text, font size).
/// Returns the chapter title when it does.
pub fn heading_from_lines(lines: &[(String, f32)]) -> Option<String> {
    let re = heading_regex();
    for (pos, (line, size)) in lines.iter().take(6).enumerate() {
        let Some(caps) = re.captures(line) else { continue };
        let mut title = line.clone();
        let rest = caps.get(3).map_or("", |m| m.as_str()).trim();
        if rest.is_empty() {
            if let Some((next, next_size)) = lines.get(pos + 1) {
                // "Chapter 3" followed by a similarly large line is the chapter's name, not body text.
                if next.chars().count() < 80 && *next_size >= 0.7 * *size {
                    title = format!("{line} - {next}");
                }
            }
        }
        return Some(title.split_whitespace().collect::<Vec<_>>().join(" "));
    }
    None
}

/// For PDFs without bookmarks: find pages that open with "Chapter N" style headings.
pub fn detect_headings(doc: &Document, page_count: u32) -> Result<Vec<TocEntry>> {
    let mut found: Vec<TocEntry> = Vec::new();
    let mut last_key = String::new();
    for index in 0..page_count {
        let page = doc.load_page(index as i32)?;
        let text = page.to_text_page(TextPageFlags::empty())?;
        let lines = sized_lines(&text, 8);
        if let Some(title) = heading_from_lines(&lines) {
            let key = title.to_lowercase();
            if key != last_key {
                // running headers repeat on every page of a chapter, so only the first counts
                found.push(TocEntry { level: 1, title, page: index + 1 });
                last_key = key;
            }
        }
    }
    Ok(found)
}

/// The first `max` non-empty lines of a page with their largest font size.
fn sized_lines(text: &mupdf::text_page::TextPage, max: usize) -> Vec<(String, f32)> {
    let mut lines = Vec::new();
    for block in text.structured().blocks {
        if let TextBlockContent::Text { lines: block_lines } = block.content {
            for line in block_lines {
                let t = line.text.trim();
                if t.is_empty() {
                    continue;
                }
                let size = line.chars.iter().map(|c| c.size).fold(0.0_f32, f32::max);
                lines.push((t.to_string(), size));
                if lines.len() >= max {
                    return lines;
                }
            }
        }
    }
    lines
}

/// A rendered page, 8-bit RGBA.
pub struct Thumb {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Render the given 1-based pages as small images, `width` pixels wide, calling `each` for every page until it returns false.
/// Runs on whatever thread calls it (MuPDF contexts are per thread).
pub fn render_thumbnails(pdf_path: &Path, pages: &[u32], width: f32, mut each: impl FnMut(u32, Thumb) -> bool) -> Result<()> {
    let doc = Document::open(path_str(pdf_path)?)?;
    for &number in pages {
        if number == 0 {
            continue;
        }
        let page = doc.load_page(number as i32 - 1)?;
        let bounds = page.bounds()?;
        let scale = width / (bounds.x1 - bounds.x0).max(1.0);
        let mut ctm = Matrix::IDENTITY;
        ctm.scale(scale, scale);
        let pix = page.to_pixmap(&ctm, &Colorspace::device_rgb(), false, true)?;
        let (w, h, n) = (pix.width() as usize, pix.height() as usize, pix.n() as usize);
        let samples = pix.samples();
        let mut rgba = Vec::with_capacity(w * h * 4);
        for px in samples.chunks_exact(n).take(w * h) {
            rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
        }
        if !each(number, Thumb { width: w as u32, height: h as u32, rgba }) {
            break; // the caller no longer wants them (the book was closed)
        }
    }
    Ok(())
}

/// Write one chapter's pages to exactly `out_path` (used by "Save as...").
pub fn write_chapter(pdf_path: &Path, ch: &Chapter, out_path: &Path) -> Result<()> {
    let pdf_str = path_str(pdf_path)?;
    let page_count = Document::open(pdf_str)?.page_count()?.max(0) as u32;
    validate(std::slice::from_ref(ch), page_count)?;
    let mut doc = PdfDocument::open(pdf_str)?;
    // keep only this chapter's pages; bookmarks would point at deleted pages
    doc.select_pages(PageRange::new((ch.start - 1) as usize, ch.end as usize))?;
    doc.delete_outlines()?;
    let mut options = PdfWriteOptions::default();
    options.set_garbage_level(3); // drop everything only the removed pages used
    options.set_compress(true);
    doc.save_with_options(path_str(out_path)?, options)
        .with_context(|| format!("Could not write {}", out_path.display()))?;
    Ok(())
}

