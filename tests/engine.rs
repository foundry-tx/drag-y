//! End-to-end tests of the engine against real PDF/EPUB files.

use std::fs;
use std::path::{Path, PathBuf};

use chapter_splitter::engine::*;
use mupdf::{Document, TextPageFlags};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

/// A fresh empty scratch directory unique to this test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("chapter-splitter-test-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn page_count(path: &Path) -> i32 {
    Document::open(path.to_str().unwrap()).unwrap().page_count().unwrap()
}

fn first_page_text(path: &Path) -> String {
    let doc = Document::open(path.to_str().unwrap()).unwrap();
    doc.load_page(0).unwrap().to_text_page(TextPageFlags::empty()).unwrap().to_text().unwrap()
}

#[test]
fn pdf_with_bookmarks_is_split_on_the_right_pages() {
    let work = scratch("bm");
    let book = load(&fixture("bookmarks.pdf"), &work).unwrap();
    assert_eq!(book.method, Method::Bookmarks);
    assert_eq!(book.page_count, 30);
    assert_eq!(levels(&book.toc), vec![1]);

    let chapters = build_chapters(&book.toc, book.page_count, default_level(&book.toc));
    let ranges: Vec<_> = chapters.iter().map(|c| (c.title.as_str(), c.start, c.end)).collect();
    assert_eq!(
        ranges,
        vec![
            ("Intro", 1, 5),
            ("The Journey", 6, 13),
            ("The Storm", 14, 21),
            ("Home Again", 22, 26),
            ("Epilogue", 27, 28),
            ("Notes", 29, 30),
        ]
    );

    let out = work.join("out");
    let mut ticks = Vec::new();
    let files = split(&book.pdf_path, &chapters, &out, |d, t| ticks.push((d, t))).unwrap();
    assert_eq!(files.len(), 6);
    assert_eq!(ticks.last(), Some(&(6, 6)));
    assert_eq!(files[2].file_name().unwrap(), "03 - The Storm.pdf");

    let original = fs::metadata(fixture("bookmarks.pdf")).unwrap().len();
    for (file, ch) in files.iter().zip(&chapters) {
        assert_eq!(page_count(file) as u32, ch.end - ch.start + 1, "{}", ch.title);
        assert!(fs::metadata(file).unwrap().len() < original, "{} should be smaller than the book", ch.title);
    }
    assert!(first_page_text(&files[1]).contains("physical page 6"));
    assert!(first_page_text(&files[2]).contains("physical page 14"));
}

#[test]
fn pdf_without_bookmarks_falls_back_to_headings() {
    let book = load(&fixture("headings.pdf"), &scratch("hd")).unwrap();
    assert_eq!(book.method, Method::Headings);
    let found: Vec<_> = book.toc.iter().map(|e| (e.title.as_str(), e.page)).collect();
    assert_eq!(
        found,
        vec![("Chapter 1 - The Beginning", 1), ("Chapter 2: Trouble", 4), ("CHAPTER III", 8)]
    );
}

#[test]
fn pdf_with_nothing_detectable_reports_none() {
    let book = load(&fixture("plain.pdf"), &scratch("pl")).unwrap();
    assert_eq!(book.method, Method::None);
    assert!(book.toc.is_empty());
    assert_eq!(book.page_count, 5);
}

#[test]
fn epub_is_converted_and_split_by_its_contents_list() {
    let work = scratch("epub");
    let temp_pdf;
    {
        let book = load(&fixture("book.epub"), &work).unwrap();
        assert_eq!(book.method, Method::Bookmarks);
        assert_eq!(book.title, "Test Epub");
        let titles: Vec<_> = book.toc.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(titles, vec!["Chapter 1: Story 1", "Chapter 2: Story 2", "Chapter 3: Story 3", "Chapter 4: Story 4"]);
        assert!(book.pdf_path.exists());
        temp_pdf = book.pdf_path.clone();

        let chapters = build_chapters(&book.toc, book.page_count, 1);
        let files = split(&book.pdf_path, &chapters, &work.join("out"), |_, _| {}).unwrap();
        assert_eq!(files.len(), 4);
        for (i, file) in files.iter().enumerate() {
            assert!(first_page_text(file).contains(&format!("Chapter {}: Story {}", i + 1, i + 1)));
        }
    }
    assert!(!temp_pdf.exists(), "the converted temp PDF should be removed when the book is dropped");
}

#[test]
fn bad_input_gives_errors_not_panics() {
    let work = scratch("bad");
    let garbage = work.join("garbage.pdf");
    fs::write(&garbage, b"this is not a pdf").unwrap();
    assert!(load(&garbage, &work).is_err());

    let text = work.join("notes.txt");
    fs::write(&text, b"hello").unwrap();
    let err = load(&text, &work).unwrap_err().to_string();
    assert!(err.contains(".pdf and .epub"), "{err}");

    assert!(load(&work.join("missing.pdf"), &work).is_err());
}

#[test]
fn split_rejects_invalid_ranges_instead_of_fixing_them() {
    let work = scratch("inv");
    let bad = Chapter { title: "x".into(), start: 3, end: 99, enabled: true };
    let err = split(&fixture("plain.pdf"), &[bad], &work.join("out"), |_, _| {}).unwrap_err();
    assert!(err.to_string().contains("invalid"), "{err}");
    assert!(!work.join("out").exists(), "nothing should be written when validation fails");
}

#[test]
fn a_single_chapter_keeps_its_place_in_the_file_name() {
    let work = scratch("one");
    let book = load(&fixture("bookmarks.pdf"), &work).unwrap();
    let chapters = build_chapters(&book.toc, book.page_count, 1);
    let pick = vec![(3, chapters[2].clone())];
    let files = split_picks(&book.pdf_path, &pick, chapters.len(), &work.join("out"), |_, _| {}).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].file_name().unwrap(), "03 - The Storm.pdf");
    assert_eq!(page_count(&files[0]), 8);

    let bad = vec![(9, chapters[0].clone())];
    assert!(split_picks(&book.pdf_path, &bad, 6, &work.join("out2"), |_, _| {}).is_err());
}

#[test]
fn a_chapter_can_be_written_to_any_chosen_path() {
    let work = scratch("as");
    let book = load(&fixture("bookmarks.pdf"), &work).unwrap();
    let ch = build_chapters(&book.toc, book.page_count, 1)[1].clone();
    let target = work.join("my favourite.pdf");
    write_chapter(&book.pdf_path, &ch, &target).unwrap();
    assert_eq!(page_count(&target), 8);
    assert!(first_page_text(&target).contains("physical page 6"));
}

#[test]
fn opening_the_same_epub_twice_keeps_the_second_copy_alive() {
    let work = scratch("twice");
    let first = load(&fixture("book.epub"), &work).unwrap();
    let second = load(&fixture("book.epub"), &work).unwrap();
    assert_ne!(first.pdf_path, second.pdf_path);
    // EPUB pages are laid out with the fonts of the machine, so the count differs between systems
    let pages = first.page_count;
    drop(first); // the app drops the old book after the new one loads
    assert!(second.pdf_path.exists());
    assert_eq!(second.page_count, pages);
    assert!(pages > 0);
}

#[test]
fn thumbnails_are_rendered_for_the_requested_pages() {
    let work = scratch("thumbs");
    let book = load(&fixture("bookmarks.pdf"), &work).unwrap();
    let mut got = Vec::new();
    render_thumbnails(&book.pdf_path, &[1, 6, 30], 80.0, |page, t| {
        assert_eq!(t.width, 80);
        assert!(t.height > 0);
        assert_eq!(t.rgba.len(), (t.width * t.height * 4) as usize);
        got.push(page);
        true
    })
    .unwrap();
    assert_eq!(got, vec![1, 6, 30]);
    // returning false stops early
    let mut n = 0;
    render_thumbnails(&book.pdf_path, &[1, 2, 3], 40.0, |_, _| {
        n += 1;
        false
    })
    .unwrap();
    assert_eq!(n, 1);
}

#[test]
fn a_huge_chapter_with_sections_is_opened_into_its_sections() {
    let work = scratch("nested");
    let book = load(&fixture("nested.pdf"), &work).unwrap();
    // depth 1 alone would hide the talks inside "Eleven Talks" (pages 6-55 of 60)
    let plain = build_chapters(&book.toc, book.page_count, 1);
    assert!(plain.iter().any(|c| c.title == "Eleven Talks" && c.end - c.start + 1 == 50));

    let smart = build_chapters_smart(&book.toc, book.page_count, 1);
    let titles: Vec<&str> = smart.iter().map(|(c, _)| c.title.as_str()).collect();
    assert!(titles.contains(&"Talk 3") && !titles.contains(&"Eleven Talks"));
    assert!(titles.contains(&"Foreword") && titles.contains(&"Notes"));

    // the sections cover the parent exactly, with no gap and no overlap
    let talks: Vec<&Chapter> = smart.iter().map(|(c, _)| c).filter(|c| c.title.starts_with("Talk")).collect();
    assert_eq!(talks.first().unwrap().start, 8);
    assert_eq!(talks.last().unwrap().end, 55);
    for pair in talks.windows(2) {
        assert_eq!(pair[0].end + 1, pair[1].start);
    }
    assert!(smart.iter().all(|(c, _)| c.is_valid(book.page_count)));

    // and Split on the original chapter gives the same sections
    let parent = plain.iter().find(|c| c.title == "Eleven Talks").unwrap();
    assert_eq!(sub_chapters(&book.toc, book.page_count, parent, 1).len(), 5);
    // a small chapter without sections is left alone
    let foreword = plain.iter().find(|c| c.title == "Foreword").unwrap();
    assert!(sub_chapters(&book.toc, book.page_count, foreword, 1).is_empty());
}
