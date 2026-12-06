import { useEffect, useMemo, useState } from "react";
import { motion } from "motion/react";
import { api, DeckNode, NotetypeInfo, flattenDecks } from "../api";
import { speak } from "../audio";

export function AddCard({ decks, defaultDeckId, onChanged }: { decks: DeckNode[]; defaultDeckId: number | null; onChanged: () => void }) {
  const [types, setTypes] = useState<NotetypeInfo[]>([]);
  const [typeId, setTypeId] = useState<number | null>(null);
  const [deckId, setDeckId] = useState<number | null>(defaultDeckId);
  const [newDeck, setNewDeck] = useState("");
  const [values, setValues] = useState<string[]>([]);
  const [tags, setTags] = useState("");
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const flat = useMemo(() => flattenDecks(decks), [decks]);

  useEffect(() => {
    api.notetypes().then((t) => {
      setTypes(t);
      const pref = t.find((x) => x.name.startsWith("Inglês")) ?? t.find((x) => x.name === "Básico") ?? t[0];
      if (pref) setTypeId(pref.id);
    });
  }, []);
  useEffect(() => {
    if (deckId === null && flat.length) setDeckId(flat[0].id);
  }, [flat, deckId]);

  const nt = types.find((t) => t.id === typeId);
  useEffect(() => {
    if (nt) setValues((v) => nt.fields.map((_, i) => v[i] ?? ""));
  }, [nt]);

  const save = async () => {
    if (!nt) return;
    try {
      let target = deckId;
      if (newDeck.trim()) target = await api.createDeck(newDeck.trim());
      if (target === null) target = await api.createDeck("Minhas cartas");
      await api.addNote(nt.id, target, values, tags);
      setMsg({ ok: true, text: "Carta criada!" });
      setValues(nt.fields.map(() => ""));
      setNewDeck("");
      if (target !== deckId) setDeckId(target);
      onChanged();
    } catch (e) {
      setMsg({ ok: false, text: String(e) });
    }
  };

  return (
    <div className="page">
      <h1>Criar carta</h1>
      <motion.div className="panel" initial={{ y: 12, opacity: 0 }} animate={{ y: 0, opacity: 1 }}>
        <div className="grid2">
          <div className="field">
            <label htmlFor="nt">Tipo de carta</label>
            <select id="nt" value={typeId ?? ""} onChange={(e) => setTypeId(Number(e.target.value))}>
              {types.map((t) => (
                <option key={t.id} value={t.id}>
                  {t.name}
                </option>
              ))}
            </select>
          </div>
          <div className="field">
            <label htmlFor="deck">Baralho</label>
            <select id="deck" value={deckId ?? ""} onChange={(e) => setDeckId(Number(e.target.value))}>
              {flat.map((d) => (
                <option key={d.id} value={d.id}>
                  {"  ".repeat(d.depth) + d.name}
                </option>
              ))}
            </select>
          </div>
        </div>
        <div className="field">
          <label htmlFor="newdeck">…ou crie um baralho novo</label>
          <input id="newdeck" placeholder="Ex.: Inglês::Verbos" value={newDeck} onChange={(e) => setNewDeck(e.target.value)} />
        </div>
        {nt?.fields.map((f, i) => (
          <div className="field" key={f}>
            <label htmlFor={`f${i}`}>{f}</label>
            <div className="row">
              <textarea
                id={`f${i}`}
                style={{ flexGrow: 1 }}
                value={values[i] ?? ""}
                onChange={(e) => setValues((v) => v.map((x, j) => (j === i ? e.target.value : x)))}
              />
              {i === 0 && (
                <button className="icon-btn" aria-label="Ouvir em inglês" title="Ouvir em inglês" onClick={() => speak(values[0] ?? "", "en_US", 1)}>
                  <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" aria-hidden="true">
                    <path d="M4 9v6h4l5 4V5L8 9z" /><path d="M16 9a4 4 0 0 1 0 6" />
                  </svg>
                </button>
              )}
            </div>
          </div>
        ))}
        {nt?.kind === "cloze" && <span className="hint">Marque a parte escondida assim: I {"{{c1::went}}"} home.</span>}
        {nt?.fields.some((f) => /áudio|audio|som|sound/i.test(f)) && (
          <span className="hint">Num campo de áudio, deixe vazio para usar a voz do Windows.</span>
        )}
        {nt?.name.startsWith("Inglês") && (
          <span className="hint">Sem arquivo de áudio, o TicoTico lê a palavra com a voz em inglês do Windows.</span>
        )}
        <div className="field">
          <label htmlFor="tags">Etiquetas (opcional)</label>
          <input id="tags" placeholder="verbos viagem" value={tags} onChange={(e) => setTags(e.target.value)} />
        </div>
        <div className="row" style={{ justifyContent: "space-between" }}>
          <span style={{ fontWeight: 800, color: msg?.ok ? "var(--green-dark)" : "var(--red-dark)" }}>{msg?.text}</span>
          <button className="btn green" onClick={save}>
            Adicionar carta
          </button>
        </div>
      </motion.div>
    </div>
  );
}
