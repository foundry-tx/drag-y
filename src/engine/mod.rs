//! Chapter detection and splitting. No GUI code in here, so it can be tested on its own.
//!
//! * [`pdf`]  - the PDF engine: bookmarks, heading detection, cutting pages out, thumbnails.
//! * [`epub`] - the EPUB engine: lays an EPUB out and renders it to a PDF for the PDF engine.
//! * this file - the shared model (books, chapters), chapter building, file names, saving.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use mupdf::{Document, MetadataName};

pub mod epub;
pub mod pdf;

pub use pdf::{Thumb, heading_from_lines, render_thumbnails, write_chapter};

pub const MAX_CHAPTERS: usize = 500;

/// One bookmark / table-of-contents row. `page` is 1-based.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TocEntry {
    pub level: u32,
    pub title: String,
    pub page: u32,
}

/// A chapter to export. `start` and `end` are 1-based and inclusive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chapter {
    pub title: String,
    pub start: u32,
    pub end: u32,
    pub enabled: bool,
}

impl Chapter {
    pub fn is_valid(&self, page_count: u32) -> bool {
        1 <= self.start && self.start <= self.end && self.end <= page_count
    }
}

/// How the chapters were found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// The file's own bookmarks / table of contents.
    Bookmarks,
    /// Guessed from "Chapter N" headings because there were no bookmarks.
    Headings,
    /// Nothing could be detected.
    None,
}

/// A loaded book, always backed by a PDF on disk (EPUBs are converted first).
#[derive(Debug)]
pub struct Book {
    pub title: String,
    pub page_count: u32,
    pub toc: Vec<TocEntry>,
    pub method: Method,
    pub pdf_path: PathBuf,
    /// True when `pdf_path` is our own converted copy, deleted when the Book is dropped.
    is_temp: bool,
}

impl Drop for Book {
    fn drop(&mut self) {
        if self.is_temp {
            let _ = fs::remove_file(&self.pdf_path);
        }
    }
}

// --------------------------------------------------------------------------- loading

/// Open a PDF or EPUB. `work_dir` receives the converted PDF for EPUBs.
pub fn load(path: &Path, work_dir: &Path) -> Result<Book> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if ext != "pdf" && ext != "epub" {
        bail!("Only .pdf and .epub files are supported.");
    }
    let src = path_str(path)?;
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "book".into());

    let mut doc = Document::open(src)
        .map_err(|e| anyhow::anyhow!("Could not open this {} file: {e}", ext.to_uppercase()))?;
    if doc.needs_password()? {
        bail!("This file is password-protected. Remove the password first.");
    }
    let meta_title = doc.metadata(MetadataName::Title).unwrap_or_default();

    let (pdf_path, is_temp, outlines) = if ext == "epub" {
        let (out, outlines) = epub::to_pdf(&mut doc, work_dir, &stem)?;
        (out, true, outlines)
    } else {
        (path.to_path_buf(), false, pdf::outlines(&doc)?)
    };

    // From here the Book owns the temp file, so it is cleaned up even if a later step fails.
    let mut book = Book {
        title: String::new(),
        page_count: 0,
        toc: Vec::new(),
        method: Method::None,
        pdf_path,
        is_temp,
    };
    let pdf = Document::open(path_str(&book.pdf_path)?)?;
    let page_count = pdf.page_count()?.max(0) as u32;
    if page_count == 0 {
        bail!("This file has no pages.");
    }

    let mut toc = Vec::new();
    pdf::flatten_outlines(&outlines, 1, &mut toc);
    let mut toc = clean_toc(toc, page_count);
    let mut method = Method::Bookmarks;
    if toc.is_empty() {
        toc = pdf::detect_headings(&pdf, page_count)?;
        method = if toc.is_empty() { Method::None } else { Method::Headings };
    }

    book.title = if meta_title.trim().is_empty() { stem } else { meta_title.trim().to_string() };
    book.page_count = page_count;
    book.toc = toc;
    book.method = method;
    Ok(book)
}

pub(crate) fn path_str(path: &Path) -> Result<&str> {
    path.to_str().context("The file path contains characters that are not valid UTF-8.")
}

/// Tidy titles and clamp pages into the book.
fn clean_toc(toc: Vec<TocEntry>, page_count: u32) -> Vec<TocEntry> {
    toc.into_iter()
        .filter(|e| e.page >= 1)
        .map(|e| {
            let title = e.title.split_whitespace().collect::<Vec<_>>().join(" ");
            TocEntry {
                level: e.level,
                title: if title.is_empty() { "Untitled".into() } else { title },
                page: e.page.min(page_count),
            }
        })
        .collect()
}

/// Which bookmark depth most likely means "chapter".
pub fn default_level(toc: &[TocEntry]) -> u32 {
    let mut counts: BTreeMap<u32, usize> = BTreeMap::new();
    for e in toc {
        *counts.entry(e.level).or_default() += 1;
    }
    for (level, count) in &counts {
        if *count >= 5 {
            return *level;
        }
    }
    counts.keys().next_back().copied().unwrap_or(1)
}

/// The bookmark depths present in the book.
pub fn levels(toc: &[TocEntry]) -> Vec<u32> {
    let mut v: Vec<u32> = toc.iter().map(|e| e.level).collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// Chapters = bookmarks at `level`; each runs until the next bookmark at the same or a higher level.
/// Assumes chapters start on a new page.
pub fn build_chapters(toc: &[TocEntry], page_count: u32, level: u32) -> Vec<Chapter> {
    let mut chapters = Vec::new();
    for (i, entry) in toc.iter().enumerate() {
        if entry.level != level {
            continue;
        }
        let mut end = page_count;
        if let Some(next) = toc[i + 1..].iter().find(|n| n.level <= level) {
            end = if next.page > entry.page { next.page - 1 } else { entry.page };
        }
        chapters.push(Chapter { title: entry.title.clone(), start: entry.page, end, enabled: true });
    }
    if let Some(first) = chapters.first() {
        if first.start > 1 {
            let front = Chapter {
                title: "Front matter".into(),
                start: 1,
                end: first.start - 1,
                enabled: false,
            };
            chapters.insert(0, front);
        }
    }
    chapters
}

/// The sections bookmarked inside `parent` (a chapter built at bookmark depth `level`).
/// Empty when it has fewer than two, so there is nothing worth splitting.
pub fn sub_chapters(toc: &[TocEntry], page_count: u32, parent: &Chapter, level: u32) -> Vec<Chapter> {
    let Some(i) = toc
        .iter()
        .position(|e| e.level == level && e.page == parent.start && e.title == parent.title)
        .or_else(|| toc.iter().position(|e| e.level == level && e.page == parent.start))
    else {
        return Vec::new();
    };
    let kids: Vec<&TocEntry> = toc[i + 1..]
        .iter()
        .take_while(|e| e.level > level)
        .filter(|e| e.level == level + 1)
        .collect();
    if kids.len() < 2 {
        return Vec::new();
    }
    let last_page = parent.end.min(page_count);
    kids.iter()
        .enumerate()
        .map(|(k, e)| {
            let end = match kids.get(k + 1) {
                Some(next) if next.page > e.page => next.page - 1,
                Some(_) => e.page,
                None => last_page,
            };
            Chapter { title: e.title.clone(), start: e.page, end: end.clamp(e.page, last_page.max(e.page)), enabled: true }
        })
        .filter(|c| c.start <= page_count)
        .collect()
}

/// Like [`build_chapters`], but a chapter that takes up more than a quarter of the book and has
/// sections inside is opened up into those sections (a "chapter" such as "Part Two: Eleven Talks").
/// Each chapter comes with the bookmark depth it was built at.
pub fn build_chapters_smart(toc: &[TocEntry], page_count: u32, level: u32) -> Vec<(Chapter, u32)> {
    fn expand(toc: &[TocEntry], page_count: u32, ch: Chapter, level: u32, depth: u32, out: &mut Vec<(Chapter, u32)>) {
        let span = ch.end.saturating_sub(ch.start) + 1;
        if depth < 3 && span * 4 > page_count {
            let kids = sub_chapters(toc, page_count, &ch, level);
            if !kids.is_empty() {
                for kid in kids {
                    expand(toc, page_count, kid, level + 1, depth + 1, out);
                }
                return;
            }
        }
        out.push((ch, level));
    }
    let mut out = Vec::new();
    for ch in build_chapters(toc, page_count, level) {
        expand(toc, page_count, ch, level, 0, &mut out);
    }
    out
}

// --------------------------------------------------------------------------- writing

pub fn safe_filename(title: &str, limit: usize) -> String {
    let cleaned: String = title
        .chars()
        .map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { ' ' } else { c })
        .collect();
    let joined = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let truncated: String = joined.chars().take(limit).collect();
    let trimmed = truncated.trim_matches(|c: char| c == ' ' || c == '.');
    if trimmed.is_empty() { "chapter".into() } else { trimmed.to_string() }
}

pub fn validate(chapters: &[Chapter], page_count: u32) -> Result<()> {
    if chapters.is_empty() {
        bail!("Select at least one chapter.");
    }
    if chapters.len() > MAX_CHAPTERS {
        bail!("Too many chapters (max {MAX_CHAPTERS}).");
    }
    for ch in chapters {
        if !ch.is_valid(page_count) {
            bail!(
                "\"{}\": pages {}-{} are invalid (the book has {} pages).",
                ch.title, ch.start, ch.end, page_count
            );
        }
    }
    Ok(())
}

/// File name for chapter `n` (1-based) of `total`: "03 - The Storm.pdf".
pub fn chapter_filename(n: usize, total: usize, title: &str) -> String {
    let width = total.to_string().len().max(2);
    format!("{n:0width$} - {}.pdf", safe_filename(title, 80))
}

/// Write one PDF per chapter into `out_dir`. Calls `progress(done, total)` after each file.
pub fn split(
    pdf_path: &Path,
    chapters: &[Chapter],
    out_dir: &Path,
    progress: impl FnMut(usize, usize),
) -> Result<Vec<PathBuf>> {
    let picks: Vec<(usize, Chapter)> =
        chapters.iter().cloned().enumerate().map(|(i, c)| (i + 1, c)).collect();
    split_picks(pdf_path, &picks, chapters.len(), out_dir, progress)
}

/// Write the given chapters, each with its own file number (`1..=total`), so one chapter
/// can be saved on its own and still get the same file name it would get in a full split.
pub fn split_picks(
    pdf_path: &Path,
    picks: &[(usize, Chapter)],
    total: usize,
    out_dir: &Path,
    mut progress: impl FnMut(usize, usize),
) -> Result<Vec<PathBuf>> {
    let pdf_str = path_str(pdf_path)?;
    let page_count = Document::open(pdf_str)?.page_count()?.max(0) as u32;
    let chapters: Vec<Chapter> = picks.iter().map(|(_, c)| c.clone()).collect();
    validate(&chapters, page_count)?;
    if let Some((n, _)) = picks.iter().find(|(n, _)| *n == 0 || *n > total) {
        bail!("Chapter number {n} is outside 1-{total}.");
    }
    fs::create_dir_all(out_dir)
        .with_context(|| format!("Could not create the folder {}", out_dir.display()))?;

    let mut written = Vec::with_capacity(picks.len());
    for (done, (number, ch)) in picks.iter().enumerate() {
        let out_path = out_dir.join(chapter_filename(*number, total, &ch.title));
        write_chapter(pdf_path, ch, &out_path)?;
        written.push(out_path);
        progress(done + 1, picks.len());
    }
    Ok(written)
}

// --------------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    fn e(level: u32, title: &str, page: u32) -> TocEntry {
        TocEntry { level, title: title.into(), page }
    }

    fn toc() -> Vec<TocEntry> {
        vec![
            e(1, "Part I", 1),
            e(2, "One", 3),
            e(2, "Two", 7),
            e(1, "Part II", 12),
            e(2, "Three", 13),
            e(2, "Four", 18),
        ]
    }

    #[test]
    fn default_level_picks_chapter_depth() {
        assert_eq!(default_level(&toc()), 2);
        let many: Vec<_> = (1..=7).map(|i| e(1, "c", i)).collect();
        assert_eq!(default_level(&many), 1);
        assert_eq!(default_level(&[]), 1);
    }

    #[test]
    fn chapters_stop_at_the_next_part() {
        let got: Vec<_> = build_chapters(&toc(), 20, 2)
            .into_iter()
            .map(|c| (c.title, c.start, c.end, c.enabled))
            .collect();
        assert_eq!(
            got,
            vec![
                ("Front matter".to_string(), 1, 2, false),
                ("One".to_string(), 3, 6, true),
                ("Two".to_string(), 7, 11, true),
                ("Three".to_string(), 13, 17, true),
                ("Four".to_string(), 18, 20, true),
            ]
        );
    }

    #[test]
    fn same_page_chapters_never_go_backwards() {
        let t = vec![e(1, "A", 5), e(1, "B", 5), e(1, "C", 9)];
        let got: Vec<_> = build_chapters(&t, 10, 1).iter().map(|c| (c.start, c.end)).collect();
        assert_eq!(got, vec![(1, 4), (5, 5), (5, 8), (9, 10)]);
    }

    #[test]
    fn filenames_are_safe() {
        assert_eq!(safe_filename("Ch 1: \"Why?\" / How*", 80), "Ch 1 Why How");
        assert_eq!(safe_filename("///", 80), "chapter");
        assert_eq!(safe_filename("..hidden..", 80), "hidden");
        assert_eq!(chapter_filename(2, 3, "Middle: Part"), "02 - Middle Part.pdf");
        assert_eq!(chapter_filename(7, 120, "X"), "007 - X.pdf");
    }

    fn l(text: &str, size: f32) -> (String, f32) {
        (text.to_string(), size)
    }

    #[test]
    fn heading_with_big_subtitle_merges() {
        let lines = [l("Chapter 1", 20.0), l("The Beginning", 20.0), l("Body text", 11.0)];
        assert_eq!(heading_from_lines(&lines).as_deref(), Some("Chapter 1 - The Beginning"));
    }

    #[test]
    fn heading_followed_by_body_text_does_not_merge() {
        let lines = [l("CHAPTER III", 20.0), l("It was a dark night.", 11.0)];
        assert_eq!(heading_from_lines(&lines).as_deref(), Some("CHAPTER III"));
    }

    #[test]
    fn heading_with_title_on_same_line() {
        let lines = [l("Chapter 2: Trouble", 18.0), l("text", 11.0)];
        assert_eq!(heading_from_lines(&lines).as_deref(), Some("Chapter 2: Trouble"));
    }

    #[test]
    fn ordinary_pages_are_not_headings() {
        let lines = [l("Body text on page 5", 11.0), l("Chaptering is hard", 11.0)];
        assert_eq!(heading_from_lines(&lines), None);
    }

    #[test]
    fn validation_rejects_bad_ranges() {
        let ch = |s, e| Chapter { title: "x".into(), start: s, end: e, enabled: true };
        assert!(validate(&[ch(1, 5)], 5).is_ok());
        assert!(validate(&[ch(0, 2)], 5).is_err());
        assert!(validate(&[ch(3, 2)], 5).is_err());
        assert!(validate(&[ch(1, 6)], 5).is_err());
        assert!(validate(&[], 5).is_err());
    }
}
