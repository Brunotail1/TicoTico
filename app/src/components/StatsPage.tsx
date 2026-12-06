import { useEffect, useMemo, useState } from "react";
import { motion } from "motion/react";
import { api, DeckNode, Stats, flattenDecks } from "../api";
import { Mascot } from "./Mascot";

// Sequential ramp (one hue, light to dark) for answers per day.
const RAMP = ["#F5F5F4", "#FED7AA", "#FDBA74", "#FB923C", "#EA580C", "#9A3412"];
const WEEKDAYS = ["D", "S", "T", "Q", "Q", "S", "S"];

function dayToDate(day: number) {
  // day numbers count from the epoch with a 4 AM rollover; noon avoids TZ edges
  return new Date(day * 86_400_000 + 12 * 3_600_000);
}
const fmtDate = (d: Date) => d.toLocaleDateString("pt-BR", { day: "numeric", month: "short" });

function Tooltip({ text, x, y }: { text: string; x: number; y: number }) {
  return (
    <div className="tt-tooltip" style={{ left: x, top: y }}>
      {text}
    </div>
  );
}

function Heatmap({ data }: { data: [number, number][] }) {
  const [tip, setTip] = useState<{ text: string; x: number; y: number } | null>(null);
  const max = Math.max(1, ...data.map((d) => d[1]));
  const level = (n: number) => (n === 0 ? 0 : Math.min(5, 1 + Math.floor((n / max) * 4.999)));
  // pad so the first column starts on Sunday
  const firstWeekday = dayToDate(data[0][0]).getDay();
  const cells: ([number, number] | null)[] = [...Array(firstWeekday).fill(null), ...data];
  const weeks = Math.ceil(cells.length / 7);
  return (
    <div className="heatmap-wrap" onMouseLeave={() => setTip(null)}>
      <div className="heatmap-days" aria-hidden="true">
        {WEEKDAYS.map((d, i) => (
          <span key={i}>{i % 2 ? d : ""}</span>
        ))}
      </div>
      <div className="heatmap" style={{ gridTemplateColumns: `repeat(${weeks}, 14px)` }} role="img" aria-label="Respostas por dia nos últimos 6 meses">
        {cells.map((c, i) =>
          c ? (
            <div
              key={i}
              className="hm-cell"
              style={{ background: RAMP[level(c[1])] }}
              onMouseEnter={(e) => {
                const r = (e.target as HTMLElement).getBoundingClientRect();
                setTip({ text: `${fmtDate(dayToDate(c[0]))}: ${c[1]} ${c[1] === 1 ? "resposta" : "respostas"}`, x: r.left + 7, y: r.top - 8 });
              }}
            />
          ) : (
            <div key={i} />
          ),
        )}
      </div>
      <div className="hm-legend">
        <span>menos</span>
        {RAMP.map((c) => (
          <i key={c} style={{ background: c }} />
        ))}
        <span>mais</span>
      </div>
      {tip && <Tooltip {...tip} />}
    </div>
  );
}

function Forecast({ data }: { data: number[] }) {
  const [tip, setTip] = useState<{ text: string; x: number; y: number } | null>(null);
  const max = Math.max(1, ...data);
  const H = 160;
  return (
    <div style={{ position: "relative" }} onMouseLeave={() => setTip(null)}>
      <div className="bars" style={{ height: H }} role="img" aria-label="Cartas a revisar nos próximos 30 dias">
        <div className="bars-grid" aria-hidden="true">
          <span>{max}</span>
          <span>{Math.round(max / 2)}</span>
          <span>0</span>
        </div>
        {data.map((n, i) => (
          <div
            key={i}
            className="bar-hit"
            onMouseEnter={(e) => {
              const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
              const label = i === 0 ? "Hoje" : i === 1 ? "Amanhã" : `Em ${i} dias`;
              setTip({ text: `${label}: ${n} ${n === 1 ? "carta" : "cartas"}`, x: r.left + r.width / 2, y: r.bottom - (n / max) * H - 8 });
            }}
          >
            <motion.div
              className="bar"
              initial={{ height: 0 }}
              animate={{ height: `${(n / max) * 100}%` }}
              transition={{ delay: i * 0.012, type: "spring", stiffness: 140, damping: 20 }}
            />
          </div>
        ))}
      </div>
      <div className="bars-axis">
        <span>hoje</span>
        <span>+15 dias</span>
        <span>+29 dias</span>
      </div>
      {tip && <Tooltip {...tip} />}
    </div>
  );
}

export function StatsPage({ decks, profileName }: { decks: DeckNode[]; profileName: string }) {
  const [deckId, setDeckId] = useState<number | null>(null);
  const [stats, setStats] = useState<Stats | null>(null);
  const flat = useMemo(() => flattenDecks(decks), [decks]);
  useEffect(() => {
    api.stats(deckId).then(setStats);
  }, [deckId]);

  return (
    <div className="page">
      <div className="row" style={{ justifyContent: "space-between", flexWrap: "wrap" }}>
        <h1>Estatísticas</h1>
        <div className="field" style={{ minWidth: 260 }}>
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
      {stats && (
        <>
          <div className="tiles">
            <div className="tile">
              <b>{stats.streak}</b>
              <span>{stats.streak === 1 ? "dia seguido" : "dias seguidos"}</span>
            </div>
            <div className="tile">
              <b>{stats.studied_today}</b>
              <span>respostas hoje · {stats.minutes_today} min</span>
            </div>
            <div className="tile">
              <b>{stats.retention === null ? "–" : `${Math.round(stats.retention * 100)}%`}</b>
              <span>acertos nas revisões (30 dias)</span>
            </div>
            <div className="tile">
              <b>{stats.reviews_30d}</b>
              <span>revisões em 30 dias</span>
            </div>
          </div>
          {stats.heatmap.some((d) => d[1] > 0) ? (
            <div className="panel">
              <h2>Seus dias de estudo</h2>
              <Heatmap data={stats.heatmap} />
            </div>
          ) : (
            <div className="panel stats-empty">
              <Mascot size={72} />
              <div>
                <h2>Ainda não há histórico, {profileName}</h2>
                <p className="sub">Suas estatísticas aparecem aqui conforme você estuda. Responda a primeira carta e o calendário começa a se pintar.</p>
              </div>
            </div>
          )}
          {stats.forecast.some((n) => n > 0) && (
            <div className="panel">
              <h2>Revisões nos próximos 30 dias</h2>
              <Forecast data={stats.forecast} />
            </div>
          )}
          <div className="panel">
            <h2>Suas cartas</h2>
            <div className="tiles small">
              <div className="tile"><b>{stats.new_cards}</b><span>novas</span></div>
              <div className="tile"><b>{stats.learning}</b><span>aprendendo</span></div>
              <div className="tile"><b>{stats.young}</b><span>jovens (menos de 21 dias)</span></div>
              <div className="tile"><b>{stats.mature}</b><span>maduras (21 dias ou mais)</span></div>
              <div className="tile"><b>{stats.suspended}</b><span>suspensas</span></div>
            </div>
          </div>
        </>
      )}
    </div>
  );
}
