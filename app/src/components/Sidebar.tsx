import { DeckNode, HomeStats, Profile, flattenDecks } from "../api";
import { Avatar } from "./Profiles";
import { Mascot } from "./Mascot";

export function Sidebar({
  profile,
  onSwitchProfile,
  decks,
  stats,
  activeId,
  onHome,
  onStudy,
  onImport,
  onAdd,
  current,
  onNav,
}: {
  profile: Profile;
  onSwitchProfile: () => void;
  decks: DeckNode[];
  stats: HomeStats | null;
  activeId: number | null;
  onHome: () => void;
  onStudy: (d: DeckNode) => void;
  onImport: () => void;
  onAdd: () => void;
  current: string;
  onNav: (kind: "home" | "stats" | "browse") => void;
}) {
  const flat = flattenDecks(decks);
  return (
    <aside className="sidebar">
      <button className="logo" onClick={onHome}>
        <Mascot size={40} />
        TicoTico
      </button>
      <button className="who" style={{ borderColor: profile.color }} onClick={onSwitchProfile} title="Trocar de perfil">
        <Avatar profile={profile} size={40} />
        <span className="who-text">
          <small>Estudando como</small>
          <b>{profile.name}</b>
        </span>
        <span className="who-switch">Trocar</span>
      </button>
      <div className="streak">
        <b>{stats?.streak ?? 0}</b>
        <span>
          {stats?.streak === 1 ? "dia seguido" : "dias seguidos"}
          <br />
          estudando
        </span>
      </div>
      <nav className="nav-links">
        {(
          [
            ["home", "Início"],
            ["browse", "Buscar cartas"],
            ["stats", "Estatísticas"],
          ] as const
        ).map(([k, label]) => (
          <button key={k} className={`deck-link ${current === k ? "active" : ""}`} onClick={() => (k === "home" ? onHome() : onNav(k))}>
            <span className="name">{label}</span>
          </button>
        ))}
      </nav>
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
