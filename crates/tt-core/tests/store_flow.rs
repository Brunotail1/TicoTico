use std::path::PathBuf;
use tt_core::store::Store;
use tt_core::template::AvTag;

fn fixture(name: &str) -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var("TT_FIXTURES").ok()?).join(name);
    p.exists().then_some(p)
}

#[test]
fn import_study_and_reimport() {
    let Some(colpkg) = fixture("user_legacy.colpkg") else { return };
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let s = store.import_package(&colpkg, true, |_, _| {}).unwrap();
    println!("{s:?}");
    assert_eq!(s.notes_added, 3871);
    assert_eq!(s.cards_added, 3871);
    assert!(s.media_added > 14000);

    let tree = store.deck_tree().unwrap();
    let eew = tree.iter().find(|d| d.name == "4000 Essential English Words").expect("deck");
    println!("{}: {} cards, children {:?}", eew.name, eew.total_cards, eew.children.iter().map(|c| (&c.name, c.new_count, c.review_count, c.learn_count)).collect::<Vec<_>>());
    assert_eq!(eew.children.len(), 7);
    assert_eq!(eew.total_cards, 3871);

    let card = store.next_card(eew.id).unwrap().expect("a card to study");
    println!("Q: {}\nA: {}\nintervals {:?}", &card.question[..card.question.len().min(300)], &card.answer[..card.answer.len().min(200)], card.intervals);
    assert!(!card.question.is_empty());
    let has_sound = card.question_av.iter().chain(card.answer_av.iter()).any(|a| matches!(a, AvTag::Sound { .. }));
    assert!(has_sound);
    if let Some(AvTag::Sound { file }) = card.question_av.first().or(card.answer_av.first()) {
        assert!(store.media_dir().join(file).exists(), "missing media {file}");
    }
    store.answer_card(card.card_id, 3, 4000).unwrap();
    let again = store.card_view(card.card_id).unwrap();
    assert_ne!(again.queue, 0, "card should have left the new queue");

    // reimport a modern package of the same collection: nothing duplicated
    if let Some(modern) = fixture("modern_book1.apkg") {
        let s2 = store.import_package(&modern, true, |_, _| {}).unwrap();
        println!("{s2:?}");
        assert_eq!(s2.notes_added, 0);
        assert_eq!(s2.cards_added, 0);
    }
}

#[test]
fn modern_import_fresh() {
    let Some(modern) = fixture("modern_book1.apkg") else { return };
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let s = store.import_package(&modern, true, |_, _| {}).unwrap();
    assert!(s.notes_added > 500);
    let tree = store.deck_tree().unwrap();
    assert!(!tree.is_empty());
}

#[test]
fn create_notes() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let deck = store.get_or_create_deck("Meu inglês::Verbos", 1).unwrap();
    let nts = store.notetypes().unwrap();
    let basic_rev = nts.iter().find(|n| n.name == "Básico (e cartão invertido)").unwrap();
    store.add_note(basic_rev.id, deck, &["to run".into(), "correr".into()], "verbos").unwrap();
    let cloze = nts.iter().find(|n| n.name == "Omissão de palavras").unwrap();
    store.add_note(cloze.id, deck, &["I {{c1::ran}} home {{c2::yesterday}}".into(), String::new()], "").unwrap();
    assert!(store.add_note(cloze.id, deck, &["no cloze".into()], "").is_err());
    let tree = store.deck_tree().unwrap();
    assert_eq!(tree[0].total_cards, 4);
    assert_eq!(tree[0].new_count, 4);
    let c = store.next_card(tree[0].id).unwrap().unwrap();
    assert_eq!(c.intervals.len(), 4);
    println!("{:?}", c.intervals);
}

#[test]
fn stats_browse_edit_media_backup() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("col")).unwrap();
    let deck = store.get_or_create_deck("Inglês", 1).unwrap();
    let basic = store.notetypes().unwrap().into_iter().find(|n| n.name == "Básico").unwrap();
    store.add_note(basic.id, deck, &["apple 100%".into(), "maçã".into()], "frutas").unwrap();
    store.add_note(basic.id, deck, &["house".into(), "casa".into()], "").unwrap();

    let rows = store.browse("100%", None, 50).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].text, "apple 100%");
    assert_eq!(rows[0].due_label, "nova");
    assert_eq!(store.browse("frutas", Some(deck), 50).unwrap().len(), 1);
    assert_eq!(store.browse("", None, 50).unwrap().len(), 2);

    let card = store.next_card(deck).unwrap().unwrap();
    store.answer_card(card.card_id, 3, 3000).unwrap();
    let st = store.stats(None).unwrap();
    assert_eq!(st.studied_today, 1);
    assert_eq!(st.streak, 1);
    assert_eq!(st.heatmap.len(), 182);
    assert_eq!(st.heatmap.last().unwrap().1, 1);

    let e = store.note_for_edit(rows[0].card_id).unwrap();
    assert_eq!(e.fields, vec!["apple 100%", "maçã"]);
    store.update_note(e.note_id, &["apple".into(), "maçã (fruta)".into()], "x").unwrap();
    assert_eq!(store.note_for_edit(rows[0].card_id).unwrap().fields[1], "maçã (fruta)");
    store.set_suspended(rows[0].card_id, true).unwrap();
    assert!(store.note_for_edit(rows[0].card_id).unwrap().suspended);
    store.delete_note(e.note_id).unwrap();
    assert_eq!(store.browse("", None, 50).unwrap().len(), 1);

    let src = dir.path().join("som.mp3");
    std::fs::write(&src, b"ID3abc").unwrap();
    assert_eq!(store.add_media_file(&src).unwrap(), "som.mp3");
    assert_eq!(store.add_media_file(&src).unwrap(), "som.mp3");
    std::fs::write(&src, b"ID3xyz").unwrap();
    assert_eq!(store.add_media_file(&src).unwrap(), "som-1.mp3");

    let bdir = dir.path().join("backups");
    for _ in 0..3 {
        store.backup(&bdir, 2).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1100));
    }
    assert_eq!(std::fs::read_dir(&bdir).unwrap().count(), 2);
}

#[test]
fn import_without_progress_starts_clean() {
    let Some(colpkg) = fixture("user_legacy.colpkg") else { return };
    let info = tt_core::store::inspect_package(&colpkg).unwrap();
    assert_eq!(info.cards, 3871);
    assert!(info.studied_cards > 0);
    assert!(info.reviews > 0);
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    store.import_package(&colpkg, false, |_, _| {}).unwrap();
    let st = store.stats(None).unwrap();
    assert_eq!(st.streak, 0);
    assert_eq!(st.studied_today, 0);
    assert_eq!(st.reviews_30d, 0);
    assert!(st.heatmap.iter().all(|d| d.1 == 0));
    assert_eq!(st.learning + st.young + st.mature, 0);
    assert_eq!(st.new_cards + st.suspended, 3871);
    let tree = store.deck_tree().unwrap();
    assert_eq!(tree[0].review_count + tree[0].learn_count, 0);
}

#[test]
fn copy_decks_from_other_profile() {
    let Some(colpkg) = fixture("user_legacy.colpkg") else { return };
    let a = tempfile::tempdir().unwrap();
    let mut sa = Store::open(a.path()).unwrap();
    sa.import_package(&colpkg, true, |_, _| {}).unwrap();
    drop(sa);
    let b = tempfile::tempdir().unwrap();
    let mut sb = Store::open(b.path()).unwrap();
    let s = sb.copy_from_collection(a.path().join("collection.db")).unwrap();
    assert_eq!(s.cards_added, 3871);
    assert_eq!(s.decks, vec!["4000 Essential English Words".to_string()]);
    let st = sb.stats(None).unwrap();
    assert_eq!(st.reviews_30d, 0);
    assert_eq!(st.learning + st.young + st.mature, 0);
    let tree = sb.deck_tree().unwrap();
    assert_eq!(tree[0].children.len(), 7);
    assert!(sb.next_card(tree[0].id).unwrap().is_some());
    // copying again adds nothing
    let again = sb.copy_from_collection(a.path().join("collection.db")).unwrap();
    assert_eq!(again.cards_added, 0);
}
