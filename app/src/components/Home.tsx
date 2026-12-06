import { motion } from "motion/react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { DeckNode, HomeStats, Profile } from "../api";
import { Mascot } from "./Mascot";
import { Avatar } from "./Profiles";

export const SHARED_DECKS_URL = "https://ankiweb.net/shared/decks?search=english";

function greeting() {
  const h = new Date().getHours();
  return h < 12 ? "Bom dia!" : h < 18 ? "Boa tarde!" : "Boa noite!";
}

export function Home({
  decks,
  stats,
  onStudy,
  onImport,
  onSettings,
  otherProfiles = [],
  onCopyFrom,
}: {
  otherProfiles?: Profile[];
  onCopyFrom?: (p: Profile) => void;
  decks: DeckNode[];
  stats: HomeStats | null;
  onStudy: (d: DeckNode) => void;
  onImport: () => void;
  onSettings: (d: DeckNode) => void;
}) {
  if (decks.length === 0) {
    return (
      <div className="page">
        <div className="empty">
          <Mascot size={150} />
          <h1>Bem-vindo ao TicoTico</h1>
          <p>
            Baixe um baralho de inglês no site de baralhos compartilhados e abra o arquivo .apkg aqui. Áudio, imagens e
            tradução vêm junto.
          </p>
          <div className="row">
            <button className="btn ghost" onClick={() => openUrl(SHARED_DECKS_URL)}>
              Procurar baralhos
            </button>
            <button className="btn green" onClick={onImport}>
              Abrir arquivo .apkg
            </button>
          </div>
          <p className="hint">Dica: você também pode arrastar o arquivo para esta janela.</p>
          {otherProfiles.length > 0 && onCopyFrom && (
            <div className="copy-from">
              <h2>Ou use os baralhos de outro perfil</h2>
              <p className="hint">As cartas vêm todas como novas: o progresso e as estatísticas da outra pessoa não vêm junto.</p>
              <div className="row" style={{ flexWrap: "wrap", justifyContent: "center" }}>
                {otherProfiles.map((p) => (
                  <button key={p.id} className="btn ghost copy-btn" onClick={() => onCopyFrom(p)}>
                    <Avatar profile={p} size={28} />
                    Copiar baralhos de {p.name}
                  </button>
                ))}
              </div>
            </div>
          )}
        </div>
      </div>
    );
  }

  const due = decks.reduce((s, d) => s + d.new_count + d.learn_count + d.review_count, 0);
  return (
    <div className="page">
      <div className="row" style={{ justifyContent: "space-between" }}>
        <div>
          <h1>{greeting()}</h1>
          <p className="sub">
            {due > 0 ? `Você tem ${due} cartas para hoje.` : "Nada pendente hoje. Que tal aprender palavras novas?"}
            {stats && stats.reviewed_today > 0 ? ` Já estudou ${stats.reviewed_today} hoje.` : ""}
          </p>
        </div>
        <Mascot size={72} />
      </div>
      <div className="deck-grid">
        {decks.map((d, i) => {
          const pending = d.new_count + d.learn_count + d.review_count;
          return (
            <motion.div
              key={d.id}
              className="deck-card"
              initial={{ y: 20, opacity: 0 }}
              animate={{ y: 0, opacity: 1 }}
              transition={{ delay: i * 0.05 }}
            >
              <div className="row" style={{ justifyContent: "space-between", alignItems: "flex-start" }}>
                <h3>{d.name}</h3>
                <button className="icon-btn" style={{ width: 36, height: 36 }} aria-label={`Opções de ${d.name}`} onClick={() => onSettings(d)}>
                  <svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                    <circle cx="5" cy="12" r="2" /><circle cx="12" cy="12" r="2" /><circle cx="19" cy="12" r="2" />
                  </svg>
                </button>
              </div>
              <div className="counts">
                <span className="c-new">{d.new_count} novas</span>
                <span className="c-learn">{d.learn_count} aprendendo</span>
                <span className="c-rev">{d.review_count} revisar</span>
              </div>
              <span className="hint">{d.total_cards} cartas no total</span>
              {d.children.length > 0 && (
                <div className="sub-decks">
                  {d.children.map((c) => (
                    <button key={c.id} className="chip" onClick={() => onStudy(c)}>
                      {c.name} · {c.new_count + c.learn_count + c.review_count}
                    </button>
                  ))}
                </div>
              )}
              <button className={`btn ${pending > 0 ? "" : "ghost"}`} onClick={() => onStudy(d)}>
                {pending > 0 ? "ESTUDAR" : "Ver baralho"}
              </button>
            </motion.div>
          );
        })}
      </div>
      <p className="hint">
        Quer mais? <a className="link" onClick={() => openUrl(SHARED_DECKS_URL)}>Procure baralhos de inglês</a>, baixe o
        .apkg e arraste para cá.
      </p>
    </div>
  );
}
