//! Plain data types shared by the importer and the store.

use serde::{Deserialize, Serialize};

pub const FIELD_SEP: char = '\x1f';

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Template {
    pub name: String,
    pub qfmt: String,
    pub afmt: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum NotetypeKind {
    Normal,
    Cloze,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Notetype {
    pub id: i64,
    pub name: String,
    pub kind: NotetypeKind,
    pub css: String,
    pub sort_field: u32,
    pub fields: Vec<String>,
    pub templates: Vec<Template>,
    pub latex_pre: String,
    pub latex_post: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Deck {
    pub id: i64,
    /// Full name, levels separated by "::".
    pub name: String,
    pub config_id: i64,
    pub description: String,
    pub filtered: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeckConfig {
    pub id: i64,
    pub name: String,
    pub new_per_day: u32,
    pub reviews_per_day: u32,
    /// Minutes.
    pub learn_steps: Vec<f32>,
    /// Minutes.
    pub relearn_steps: Vec<f32>,
    pub max_interval: u32,
    pub desired_retention: f32,
    /// Most recent FSRS parameters found (FSRS-6 if present, else FSRS-5).
    pub fsrs_params: Vec<f32>,
    pub graduating_interval_good: u32,
    pub graduating_interval_easy: u32,
    pub autoplay: bool,
}

impl Default for DeckConfig {
    fn default() -> Self {
        DeckConfig {
            id: 1,
            name: "Padrão".into(),
            new_per_day: 20,
            reviews_per_day: 200,
            learn_steps: vec![1.0, 10.0],
            relearn_steps: vec![10.0],
            max_interval: 36500,
            desired_retention: 0.9,
            fsrs_params: vec![],
            graduating_interval_good: 1,
            graduating_interval_easy: 4,
            autoplay: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Note {
    pub id: i64,
    pub guid: String,
    pub notetype_id: i64,
    pub mtime: i64,
    pub tags: String,
    pub fields: String,
}

impl Note {
    pub fn field_list(&self) -> Vec<&str> {
        self.fields.split(FIELD_SEP).collect()
    }
}

/// Card scheduling columns use Anki's meanings:
/// type 0=new 1=learning 2=review 3=relearning;
/// queue -3/-2 buried, -1 suspended, 0 new, 1 learning (due = unix secs),
/// 2 review (due = day), 3 day-learning (due = day), 4 preview.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Card {
    pub id: i64,
    pub note_id: i64,
    pub deck_id: i64,
    pub ord: u32,
    pub mtime: i64,
    pub ctype: i8,
    pub queue: i8,
    pub due: i64,
    pub ivl: i64,
    pub factor: i64,
    pub reps: i64,
    pub lapses: i64,
    pub left: i64,
    pub odue: i64,
    pub odid: i64,
    pub flags: i64,
    pub data: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Revlog {
    pub id: i64,
    pub card_id: i64,
    pub ease: i64,
    pub ivl: i64,
    pub last_ivl: i64,
    pub factor: i64,
    pub time: i64,
    pub rtype: i64,
}

/// Everything read out of an Anki collection file.
#[derive(Debug, Default)]
pub struct AnkiCollection {
    /// Collection creation time (unix seconds); review "due" values count days from it.
    pub crt: i64,
    pub schema: i64,
    pub fsrs_enabled: bool,
    pub notetypes: Vec<Notetype>,
    pub decks: Vec<Deck>,
    pub deck_configs: Vec<DeckConfig>,
    pub notes: Vec<Note>,
    pub cards: Vec<Card>,
    pub revlog: Vec<Revlog>,
}
