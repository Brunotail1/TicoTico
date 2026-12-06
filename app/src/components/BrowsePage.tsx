import { useEffect, useMemo, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { api, BrowseRow, DeckNode, NoteEdit, flattenDecks } from "../api";
import { FieldEditor } from "./FieldEditor";

export function BrowsePage({ decks, onChanged }: { decks: DeckNode[]; onChanged: () => void }) {
  const [query, setQuery] = useState("");
  const [deckId, setDeckId] = useState<number | null>(null);
  const [rows, setRows] = useState<BrowseRow[]>([]);
  const [selected, setSelected] = useState<number | null>(null);
  const [edit, setEdit] = useState<NoteEdit | null>(null);
  const [saved, setSaved] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const flat = useMemo(() => flattenDecks(decks), [decks]);

  const search = () => api.browse(query, deckId).then(setRows);
  useEffect(() => {
    const t = setTimeout(search, 200);
    return () => clearTimeout(t);
  }, [query, deckId]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    setConfirmDelete(false);
    setSaved(false);
    if (selected === null) return setEdit(null);
    api.noteForEdit(selected).then(setEdit);
  }, [selected]);

  const save = async () => {
    if (!edit) return;
    await api.updateNote(edit.note_id, edit.fields, edit.tags, edit.deck_id);
    setSaved(true);
    search();
    onChanged();
  };
  const toggleSuspend = async () => {
    if (!edit || selected === null) return;
    await api.setSuspended(selected, !edit.suspended);
    setEdit({ ...edit, suspended: !edit.suspended });
    search();
    onChanged();
  };
  const remove = async () => {
    if (!edit) return;
    await api.deleteNote(edit.note_id);
    setSelected(null);
    search();
    onChanged();
  };

  return (
    <div className="page" style={{ maxWidth: 1280 }}>
      <h1>Buscar cartas</h1>
      <div className="row" style={{ flexWrap: "wrap" }}>
        <div className="field" style={{ flex: "1 1 320px" }}>
          <input aria-label="Buscar" placeholder="Busque uma palavra, tradução ou etiqueta" value={query} onChange={(e) => setQuery(e.target.value)} />
        </div>
        <div className="field" style={{ flex: "0 1 260px" }}>
          <select aria-label="Baralho" value={deckId ?? ""} onChange={(e) => setDeckId(e.target.value ? Number(e.target.value) : null)}>
            <option value="">Todos os baralhos</option>
            {flat.map((d) => (
              <option key={d.id} value={d.id}>
                {"  ".repeat(d.depth) + d.name}
              </option>
            ))}
          </select>
        </div>
      </div>
      <div className="browse">
        <div className="browse-list panel" style={{ padding: 8 }}>
          {rows.length === 0 && <p className="hint" style={{ padding: 12 }}>Nenhuma carta encontrada.</p>}
          {rows.map((r) => (
            <button key={r.card_id} className={`browse-row ${selected === r.card_id ? "active" : ""}`} onClick={() => setSelected(r.card_id)}>
              <span className="browse-text">{r.text || "(sem texto)"}</span>
              <span className="browse-meta">
                {r.deck.split("::").pop()} · <span className={r.queue < 0 ? "c-learn" : ""}>{r.due_label}</span>
              </span>
            </button>
          ))}
          {rows.length === 500 && <p className="hint" style={{ padding: 12 }}>Mostrando as 500 primeiras. Refine a busca.</p>}
        </div>
        <AnimatePresence mode="wait">
          {edit && (
            <motion.div key={edit.note_id} className="panel browse-edit" initial={{ x: 20, opacity: 0 }} animate={{ x: 0, opacity: 1 }} exit={{ opacity: 0 }}>
              <div className="row" style={{ justifyContent: "space-between" }}>
                <h2>Editar carta</h2>
                <span className="hint">{edit.notetype}</span>
              </div>
              <div className="field">
                <label htmlFor="edeck">Baralho</label>
                <select id="edeck" value={edit.deck_id} onChange={(e) => setEdit({ ...edit, deck_id: Number(e.target.value) })}>
                  {flat.map((d) => (
                    <option key={d.id} value={d.id}>
                      {"  ".repeat(d.depth) + d.name}
                    </option>
                  ))}
                </select>
              </div>
              {edit.field_names.map((name, i) => (
                <FieldEditor
                  key={name}
                  id={`e${i}`}
                  label={name}
                  value={edit.fields[i]}
                  speakable={i === 0}
                  onChange={(v) => {
                    setSaved(false);
                    setEdit({ ...edit, fields: edit.fields.map((x, j) => (j === i ? v : x)) });
                  }}
                />
              ))}
              <div className="field">
                <label htmlFor="etags">Etiquetas</label>
                <input id="etags" value={edit.tags} onChange={(e) => setEdit({ ...edit, tags: e.target.value })} />
              </div>
              <div className="row" style={{ justifyContent: "space-between", flexWrap: "wrap" }}>
                <div className="row">
                  <button className="btn ghost" onClick={toggleSuspend}>
                    {edit.suspended ? "Reativar" : "Suspender"}
                  </button>
                  {confirmDelete ? (
                    <button className="btn red" onClick={remove}>Apagar mesmo</button>
                  ) : (
                    <button className="btn ghost" onClick={() => setConfirmDelete(true)}>Apagar</button>
                  )}
                </div>
                <button className="btn green" onClick={save}>
                  {saved ? "Salvo!" : "Salvar"}
                </button>
              </div>
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    </div>
  );
}
