import { useEffect, useState } from "react";
import { motion } from "motion/react";
import { api, DeckConfig, DeckNode } from "../api";

export function DeckSettings({ deck, onClose }: { deck: DeckNode; onClose: (changed: boolean) => void }) {
  const [cfg, setCfg] = useState<DeckConfig | null>(null);
  const [name, setName] = useState(deck.full_name);
  const [confirmDelete, setConfirmDelete] = useState(false);
  useEffect(() => {
    api.deckConfig(deck.id).then(setCfg);
  }, [deck.id]);

  const save = async () => {
    if (cfg) await api.setDeckConfig(deck.id, cfg);
    if (name.trim() && name.trim() !== deck.full_name) await api.renameDeck(deck.id, name.trim());
    onClose(true);
  };
  const remove = async () => {
    await api.deleteDeck(deck.id);
    onClose(true);
  };

  return (
    <div className="overlay" onClick={() => onClose(false)}>
      <motion.div className="modal" initial={{ scale: 0.9, opacity: 0 }} animate={{ scale: 1, opacity: 1 }} onClick={(e) => e.stopPropagation()}>
        <h2>Opções do baralho</h2>
        <div className="field">
          <label htmlFor="dn">Nome</label>
          <input id="dn" value={name} onChange={(e) => setName(e.target.value)} />
        </div>
        {cfg && (
          <>
            <div className="grid2">
              <div className="field">
                <label htmlFor="np">Cartas novas por dia</label>
                <input id="np" type="number" min={0} value={cfg.new_per_day} onChange={(e) => setCfg({ ...cfg, new_per_day: Number(e.target.value) })} />
              </div>
              <div className="field">
                <label htmlFor="rp">Revisões por dia</label>
                <input id="rp" type="number" min={0} value={cfg.reviews_per_day} onChange={(e) => setCfg({ ...cfg, reviews_per_day: Number(e.target.value) })} />
              </div>
            </div>
            <div className="field">
              <label htmlFor="dr">Quanto você quer lembrar: {Math.round(cfg.desired_retention * 100)}%</label>
              <input id="dr" type="range" min={0.75} max={0.97} step={0.01} value={cfg.desired_retention} onChange={(e) => setCfg({ ...cfg, desired_retention: Number(e.target.value) })} />
              <span className="hint">Mais alto = revisões mais frequentes. 90% é um bom equilíbrio.</span>
            </div>
            <label className="row" style={{ fontWeight: 700 }}>
              <input type="checkbox" checked={cfg.autoplay} onChange={(e) => setCfg({ ...cfg, autoplay: e.target.checked })} />
              Tocar o áudio automaticamente
            </label>
          </>
        )}
        <div className="row" style={{ justifyContent: "space-between" }}>
          {confirmDelete ? (
            <button className="btn red" onClick={remove}>Apagar mesmo ({deck.total_cards} cartas)</button>
          ) : (
            <button className="btn ghost" onClick={() => setConfirmDelete(true)}>Apagar baralho</button>
          )}
          <div className="row">
            <button className="btn ghost" onClick={() => onClose(false)}>Cancelar</button>
            <button className="btn green" onClick={save}>Salvar</button>
          </div>
        </div>
      </motion.div>
    </div>
  );
}
