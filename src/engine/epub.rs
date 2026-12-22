//! EPUB engine: EPUBs are reflowable, so a page size is chosen and the book is laid out and
//! rendered into a PDF. After that the PDF engine does the chapter work.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Result, bail};
use mupdf::{Document, DocumentWriter, Matrix, Outline};

use super::{path_str, safe_filename};

// EPUBs are reflowable, so a page size has to be chosen when turning them into a PDF (A5).
const EPUB_PAGE_WIDTH: f32 = 420.0;
const EPUB_PAGE_HEIGHT: f32 = 595.0;
const EPUB_FONT_EM: f32 = 11.0;

/// Lay out the EPUB (A5 pages), read its table of contents, and write a temporary PDF copy into `work_dir`.
pub fn to_pdf(doc: &mut Document, work_dir: &Path, stem: &str) -> Result<(PathBuf, Vec<Outline>)> {
    doc.layout(EPUB_PAGE_WIDTH, EPUB_PAGE_HEIGHT, EPUB_FONT_EM)?;
    let outlines = doc.outlines()?;
    fs::create_dir_all(work_dir)?;
    // unique per load: re-opening the same EPUB must not share (and later delete) the first one's file
    static LOADS: AtomicU64 = AtomicU64::new(0);
    let n = LOADS.fetch_add(1, Ordering::Relaxed);
    let out = work_dir.join(format!("{}-{}-{n}.pdf", safe_filename(stem, 40), std::process::id()));
    if let Err(e) = write_pdf(doc, &out) {
        let _ = fs::remove_file(&out); // don't leave a half-written file behind
        bail!("Could not convert this EPUB to PDF: {e:#}");
    }
    Ok((out, outlines))
}

/// Render every page of a laid-out EPUB into a PDF file, the same way `mutool convert` does.
/// (The crate's `Document::convert_to_pdf` corrupts memory, so it is deliberately not used.)
fn write_pdf(doc: &Document, out: &Path) -> Result<()> {
    let mut writer = DocumentWriter::new(path_str(out)?, "pdf", "")?;
    for index in 0..doc.page_count()? {
        let page = doc.load_page(index)?;
        let device = writer.begin_page(page.bounds()?)?;
        page.run(&device, &Matrix::IDENTITY)?;
        writer.end_page(device)?;
    }
    drop(writer); // closing the writer is what finishes the PDF file
    Ok(())
}

