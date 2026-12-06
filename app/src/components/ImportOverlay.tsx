import { motion } from "motion/react";
import { ImportSummary } from "../api";
import { Mascot } from "./Mascot";

export type ImportState =
  | { phase: "running"; stage: string; fraction: number; file: string }
  | { phase: "done"; summary: ImportSummary }
  | { phase: "error"; message: string };

export function ImportOverlay({ state, onClose }: { state: ImportState; onClose: () => void }) {
  return (
    <div className="overlay">
      <motion.div className="modal" initial={{ scale: 0.9, opacity: 0 }} animate={{ scale: 1, opacity: 1 }}>
        {state.phase === "running" && (
          <>
            <div className="row">
              <Mascot size={64} mood="busy" />
              <div>
                <h2>Importando…</h2>
                <p className="sub">{state.stage}</p>
              </div>
            </div>
            <div className="progress" style={{ height: 18 }}>
              <motion.div animate={{ width: `${Math.round(state.fraction * 100)}%` }} />
            </div>
            <span className="hint">{state.file}</span>
          </>
        )}
        {state.phase === "done" && (
          <>
            <div className="row">
              <Mascot size={64} mood="happy" />
              <h2>Baralho pronto!</h2>
            </div>
            <p className="sub">
              {state.summary.cards_added} cartas novas
              {state.summary.media_added > 0 ? `, ${state.summary.media_added} áudios e imagens` : ""}
              {state.summary.notes_updated > 0 ? `, ${state.summary.notes_updated} notas atualizadas` : ""}
              {state.summary.notes_skipped > 0 ? `. ${state.summary.notes_skipped} notas você já tinha.` : "."}
            </p>
            <button className="btn green" onClick={onClose}>
              Começar a estudar
            </button>
          </>
        )}
        {state.phase === "error" && (
          <>
            <h2>Não consegui abrir esse arquivo</h2>
            <p className="sub">{state.message}</p>
            <button className="btn" onClick={onClose}>
              Fechar
            </button>
          </>
        )}
      </motion.div>
    </div>
  );
}
