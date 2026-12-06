import { DeckNode, HomeStats, flattenDecks } from "../api";
import { Mascot } from "./Mascot";

export function Sidebar({
  decks,
  stats,
  activeId,
  onHome,
  onStudy,
  onImport,
  onAdd,
}: {
  decks: DeckNode[];
  stats: HomeStats | null;
  activeId: number | null;
  onHome: () => void;
  onStudy: (d: DeckNode) => void;
  onImport: () => void;
  onAdd: () => void;
}) {
  const flat = flattenDecks(decks);
  return (
    <aside className="sidebar">
      <button className="logo" onClick={onHome}>
        <Mascot size={40} />
        TicoTico
      </button>
      <div className="streak">
        <b>{stats?.streak ?? 0}</b>
        <span>
          {stats?.streak === 1 ? "dia seguido" : "dias seguidos"}
          <br />
          estudando
        </span>
      </div>
      <span className="label">Meus baralhos</span>
      <nav className="deck-list">
        {flat.map((d) => {
          const pending = d.new_count + d.learn_count + d.review_count;
          return (
            <button
              key={d.id}
              className={`deck-link ${activeId === d.id ? "active" : ""}`}
              style={{ paddingLeft: 12 + d.depth * 16, fontWeight: d.depth ? 600 : 800 }}
              onClick={() => onStudy(d)}
            >
              <span className="name">{d.name}</span>
              {pending > 0 && <span className="pill">{pending}</span>}
            </button>
          );
        })}
      </nav>
      <div className="spacer" />
      <button className="btn ghost" onClick={onAdd}>
        + Criar carta
      </button>
      <button className="btn green" onClick={onImport}>
        + Importar baralho
      </button>
    </aside>
  );
}
