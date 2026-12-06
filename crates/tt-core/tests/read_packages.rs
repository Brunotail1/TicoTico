//! Reads real packages. Set TT_FIXTURES to a folder with:
//! user_legacy.colpkg, legacy_book1.apkg, modern_book1.apkg, modern_full.colpkg

use std::path::PathBuf;
use tt_core::model::NotetypeKind;
use tt_core::package::{Package, PackageVersion};
use tt_core::reader::read_collection;

fn fixture(name: &str) -> Option<PathBuf> {
    let dir = std::env::var("TT_FIXTURES").ok()?;
    let p = PathBuf::from(dir).join(name);
    p.exists().then_some(p)
}

fn check(name: &str, version: PackageVersion, min_notes: usize) {
    let Some(path) = fixture(name) else {
        eprintln!("skipping {name}: no fixture");
        return;
    };
    let mut pkg = Package::open(&path).unwrap();
    assert_eq!(pkg.version, version, "{name}");
    let tmp = pkg.extract_collection().unwrap();
    let col = read_collection(tmp.path()).unwrap();
    assert!(col.notes.len() >= min_notes, "{name}: {} notes", col.notes.len());
    assert!(!col.cards.is_empty());
    let eew = col.notetypes.iter().find(|n| n.name == "4000 EEW").expect("notetype");
    assert_eq!(eew.fields[0], "Word");
    assert!(eew.templates[0].qfmt.contains("{{Word}}"));
    assert!(eew.css.contains(".card"));
    assert!(col.decks.iter().any(|d| d.name.contains("4000 Essential English Words::")));
    assert!(!col.deck_configs.is_empty());
    // media: at least one mp3 that decodes to an MP3/ID3 header
    let entry = pkg.media.iter().find(|m| m.filename.ends_with(".mp3")).cloned().expect("mp3");
    let bytes = pkg.read_media(&entry).unwrap();
    assert!(bytes.starts_with(b"ID3") || bytes[0] == 0xff, "{name}: bad mp3 header");
    if name != "modern_full.colpkg" {
        assert!(pkg.media.len() > 1000);
    }
    println!(
        "{name}: v={:?} notes={} cards={} revlog={} media={} notetypes={} cloze={}",
        pkg.version,
        col.notes.len(),
        col.cards.len(),
        col.revlog.len(),
        pkg.media.len(),
        col.notetypes.len(),
        col.notetypes.iter().filter(|n| n.kind == NotetypeKind::Cloze).count()
    );
}

#[test]
fn user_legacy_colpkg() {
    check("user_legacy.colpkg", PackageVersion::Legacy2, 3800);
}
#[test]
fn legacy_apkg() {
    check("legacy_book1.apkg", PackageVersion::Legacy2, 500);
}
#[test]
fn modern_apkg() {
    check("modern_book1.apkg", PackageVersion::Latest, 500);
}
