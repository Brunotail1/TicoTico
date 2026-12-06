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
    let s = store.import_package(&colpkg, |_, _| {}).unwrap();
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
        let s2 = store.import_package(&modern, |_, _| {}).unwrap();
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
    let s = store.import_package(&modern, |_, _| {}).unwrap();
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
