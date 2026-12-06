import { invoke, convertFileSrc } from "@tauri-apps/api/core";

export type AvTag =
  | { kind: "sound"; file: string }
  | { kind: "tts"; lang: string; voices: string[]; speed: number; text: string };

export interface DeckNode {
  id: number;
  name: string;
  full_name: string;
  new_count: number;
  learn_count: number;
  review_count: number;
  total_cards: number;
  children: DeckNode[];
}

export interface CardView {
  card_id: number;
  note_id: number;
  question: string;
  answer: string;
  question_av: AvTag[];
  answer_av: AvTag[];
  css: string;
  ord: number;
  deck_name: string;
  autoplay: boolean;
  intervals: [string, string, string, string];
  queue: number;
}

export interface StudyCounts {
  new_count: number;
  learn_count: number;
  review_count: number;
}

export interface HomeStats {
  streak: number;
  reviewed_today: number;
  total_cards: number;
}

export interface ImportSummary {
  notes_added: number;
  notes_updated: number;
  notes_skipped: number;
  cards_added: number;
  media_added: number;
  decks: string[];
}

export interface NotetypeInfo {
  id: number;
  name: string;
  kind: "normal" | "cloze";
  fields: string[];
}

export interface DeckConfig {
  id: number;
  name: string;
  new_per_day: number;
  reviews_per_day: number;
  learn_steps: number[];
  relearn_steps: number[];
  max_interval: number;
  desired_retention: number;
  fsrs_params: number[];
  graduating_interval_good: number;
  graduating_interval_easy: number;
  autoplay: boolean;
}

export interface Stats {
  streak: number;
  studied_today: number;
  minutes_today: number;
  heatmap: [number, number][];
  forecast: number[];
  retention: number | null;
  reviews_30d: number;
  new_cards: number;
  learning: number;
  young: number;
  mature: number;
  suspended: number;
  today: number;
}

export interface BrowseRow {
  card_id: number;
  note_id: number;
  text: string;
  deck: string;
  notetype: string;
  queue: number;
  ivl: number;
  due_label: string;
}

export interface NoteEdit {
  note_id: number;
  notetype: string;
  field_names: string[];
  fields: string[];
  tags: string;
  deck_id: number;
  suspended: boolean;
}

export interface Profile {
  id: string;
  name: string;
  color: string;
  created: number;
  volume: number;
}

export interface ProfilesView {
  profiles: Profile[];
  last_used: string | null;
  current: string | null;
}

export interface PackageInfo {
  notes: number;
  cards: number;
  studied_cards: number;
  reviews: number;
  media: number;
  decks: string[];
}

export const PROFILE_COLORS = ["#C2410C", "#2563EB", "#16A34A", "#9333EA", "#DB2777", "#0891B2", "#CA8A04", "#475569"];

export const api = {
  profiles: () => invoke<ProfilesView>("profiles"),
  createProfile: (name: string, color: string) => invoke<Profile>("create_profile", { name, color }),
  updateProfile: (id: string, name: string, color: string) => invoke<Profile>("update_profile", { id, name, color }),
  deleteProfile: (id: string) => invoke<void>("delete_profile", { id }),
  selectProfile: (id: string) => invoke<Profile>("select_profile", { id }),
  setVolume: (volume: number) => invoke<void>("set_volume", { volume }),
  copyFromProfile: (from: string) => invoke<ImportSummary>("copy_from_profile", { from }),
  inspectPackage: (path: string) => invoke<PackageInfo>("inspect_package", { path }),
  deckTree: () => invoke<DeckNode[]>("deck_tree"),
  homeStats: () => invoke<HomeStats>("home_stats"),
  studyCounts: (deckId: number) => invoke<StudyCounts>("study_counts", { deckId }),
  nextCard: (deckId: number) => invoke<CardView | null>("next_card", { deckId }),
  answerCard: (cardId: number, rating: number, timeMs: number) =>
    invoke<void>("answer_card", { cardId, rating, timeMs }),
  suspendCard: (cardId: number) => invoke<void>("suspend_card", { cardId }),
  importPackage: (path: string, keepProgress: boolean) =>
    invoke<ImportSummary>("import_package", { path, keepProgress }),
  notetypes: () => invoke<NotetypeInfo[]>("notetypes"),
  addNote: (notetypeId: number, deckId: number, fields: string[], tags: string) =>
    invoke<number>("add_note", { notetypeId, deckId, fields, tags }),
  createDeck: (name: string) => invoke<number>("create_deck", { name }),
  renameDeck: (deckId: number, name: string) => invoke<void>("rename_deck", { deckId, name }),
  deleteDeck: (deckId: number) => invoke<void>("delete_deck", { deckId }),
  deckConfig: (deckId: number) => invoke<DeckConfig>("deck_config", { deckId }),
  setDeckConfig: (deckId: number, config: DeckConfig) => invoke<void>("set_deck_config", { deckId, config }),
  stats: (deckId: number | null) => invoke<Stats>("stats", { deckId }),
  browse: (query: string, deckId: number | null) => invoke<BrowseRow[]>("browse", { query, deckId }),
  noteForEdit: (cardId: number) => invoke<NoteEdit>("note_for_edit", { cardId }),
  updateNote: (noteId: number, fields: string[], tags: string, deckId: number) =>
    invoke<void>("update_note", { noteId, fields, tags, deckId }),
  deleteNote: (noteId: number) => invoke<void>("delete_note", { noteId }),
  setSuspended: (cardId: number, suspended: boolean) => invoke<void>("set_suspended", { cardId, suspended }),
  addMediaFile: (path: string) => invoke<string>("add_media_file", { path }),
  takeStartupFile: () => invoke<string | null>("take_startup_file"),
};

/** Base URL where deck media (images, audio) is served. */
export const mediaBase = convertFileSrc("", "ttmedia").replace(/\/?$/, "/");

export function flattenDecks(nodes: DeckNode[], depth = 0): (DeckNode & { depth: number })[] {
  return nodes.flatMap((n) => [{ ...n, depth }, ...flattenDecks(n.children, depth + 1)]);
}
