import { useCallback, useEffect, useRef, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { api, AvTag, CardView, StudyCounts } from "../api";
import { player } from "../audio";
import { CardFrame, FrameMessage } from "./CardFrame";
import { Mascot } from "./Mascot";
import { Volume } from "./Volume";

const RATINGS = [
  { label: "Errei", cls: "red" },
  { label: "Difícil", cls: "amber" },
  { label: "Bom", cls: "green" },
  { label: "Fácil", cls: "blue" },
] as const;

export function Study({
  deckId,
  deckName,
  onExit,
  onAnswered,
}: {
  deckId: number;
  deckName: string;
  onExit: () => void;
  onAnswered: () => void;
}) {
  const [card, setCard] = useState<CardView | null | undefined>(undefined);
  const [counts, setCounts] = useState<StudyCounts | null>(null);
  const [side, setSide] = useState<"q" | "a">("q");
  const [doneCount, setDoneCount] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const [themed, setThemed] = useState(() => localStorage.getItem("tt-card-look") !== "deck");
  const toggleLook = () =>
    setThemed((t) => {
      localStorage.setItem("tt-card-look", t ? "deck" : "ticotico");
      return !t;
    });
  const typed = useRef("");
  const shownAt = useRef(Date.now());
  const busy = useRef(false);

  const load = useCallback(async () => {
    try {
      const [c, n] = await Promise.all([api.nextCard(deckId), api.studyCounts(deckId)]);
      typed.current = "";
      setSide("q");
      setCounts(n);
      setCard(c);
      shownAt.current = Date.now();
      if (c && c.autoplay) player.play(c.question_av);
    } catch (e) {
      setError(String(e));
    }
  }, [deckId]);

  useEffect(() => {
    load();
    return () => player.stop();
  }, [load]);

  const reveal = useCallback(() => {
    if (!card || side === "a") return;
    setSide("a");
    if (card.autoplay) player.play(card.answer_av);
  }, [card, side]);

  const rate = useCallback(
    async (rating: number) => {
      if (!card || side !== "a" || busy.current) return;
      busy.current = true;
      player.stop();
      try {
        await api.answerCard(card.card_id, rating, Date.now() - shownAt.current);
        setDoneCount((d) => d + 1);
        await load();
        onAnswered();
      } catch (e) {
        setError(String(e));
      } finally {
        busy.current = false;
      }
    },
    [card, side, load, onAnswered],
  );

  const replay = useCallback(() => {
    if (!card) return;
    player.play(side === "q" ? card.question_av : card.answer_av);
  }, [card, side]);

  const playRef = useCallback(
    (ref: string) => {
      if (!card) return;
      const [s, i] = ref.split(":");
      const list: AvTag[] = s === "q" ? card.question_av : card.answer_av;
      const tag = list[Number(i)];
      if (tag) player.play([tag]);
    },
    [card],
  );

  const onKey = useCallback(
    (key: string) => {
      if (key === "Escape") return onExit();
      if (side === "q" && (key === " " || key === "Enter")) return reveal();
      if (side === "a") {
        if (key === " " || key === "Enter") return rate(3);
        if (["1", "2", "3", "4"].includes(key)) return rate(Number(key));
      }
      if (key === "r" || key === "R") replay();
    },
    [side, reveal, rate, replay, onExit],
  );

  useEffect(() => {
    const h = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement)?.tagName === "INPUT") return;
      if (e.key === " ") e.preventDefault();
      onKey(e.key);
    };
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
  }, [onKey]);

  const onFrame = (m: FrameMessage) => {
    if (m.type === "key") onKey(m.key);
    else if (m.type === "play") playRef(m.av);
    else if (m.type === "typed") typed.current = m.value;
  };

  const remaining = counts ? counts.new_count + counts.learn_count + counts.review_count : 0;
  const pct = doneCount + remaining > 0 ? (doneCount / (doneCount + remaining)) * 100 : 100;

  if (card === null) {
    return (
      <div className="study">
        <motion.div className="done" initial={{ scale: 0.8, opacity: 0 }} animate={{ scale: 1, opacity: 1 }}>
          <Mascot size={140} mood="happy" />
          <h1>Tudo em dia!</h1>
          <p className="sub">
            {doneCount > 0 ? `Você estudou ${doneCount} cartas agora. ` : ""}Volte amanhã para continuar em {deckName}.
          </p>
          <button className="btn" onClick={onExit}>
            Voltar aos baralhos
          </button>
        </motion.div>
      </div>
    );
  }

  return (
    <div className="study">
      <div className="study-top">
        <button className="icon-btn" onClick={onExit} aria-label="Voltar">
          <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.6" strokeLinecap="round" aria-hidden="true">
            <path d="M15 5l-7 7 7 7" />
          </svg>
        </button>
        <div className="progress" role="progressbar" aria-valuenow={Math.round(pct)} aria-valuemin={0} aria-valuemax={100}>
          <motion.div animate={{ width: `${pct}%` }} transition={{ type: "spring", stiffness: 120, damping: 20 }} />
        </div>
        {counts && (
          <div className="counts" aria-label="Cartas restantes">
            <span className="c-new" title="Novas">{counts.new_count}</span>
            <span className="c-learn" title="Aprendendo">{counts.learn_count}</span>
            <span className="c-rev" title="Revisar">{counts.review_count}</span>
          </div>
        )}
        <Volume />
        <button
          className="icon-btn"
          onClick={toggleLook}
          aria-label={themed ? "Usar o visual do baralho" : "Usar o visual do TicoTico"}
          title={themed ? "Visual TicoTico (clique para o visual do baralho)" : "Visual do baralho (clique para o visual TicoTico)"}
          style={themed ? { background: "var(--brand)", color: "#fff" } : undefined}
        >
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
            <path d="M12 3a9 9 0 1 0 0 18c1.1 0 1.6-.8 1.6-1.6 0-.5-.2-.9-.5-1.2-.3-.3-.5-.7-.5-1.2 0-.9.7-1.6 1.6-1.6H16a5 5 0 0 0 5-5c0-4-4-7.4-9-7.4z" />
            <circle cx="7.5" cy="11" r="1" /><circle cx="10.5" cy="7.5" r="1" /><circle cx="15" cy="7.5" r="1" />
          </svg>
        </button>
        <button className="icon-btn" onClick={replay} aria-label="Repetir áudio (R)" title="Repetir áudio (R)">
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" aria-hidden="true">
            <path d="M4 9v6h4l5 4V5L8 9z" />
            <path d="M16 9a4 4 0 0 1 0 6" />
          </svg>
        </button>
      </div>

      {error && <div className="toast">{error}</div>}

      <div className="card-shell">
        <AnimatePresence mode="wait">
          {card && (
            <motion.div
              key={`${card.card_id}-${side}`}
              className="card-face"
              initial={side === "q" ? { x: 60, opacity: 0, rotate: 2 } : { rotateY: 75, opacity: 0.3 }}
              animate={{ x: 0, opacity: 1, rotate: 0, rotateY: 0 }}
              exit={side === "q" ? { rotateY: -75, opacity: 0.3 } : { x: -80, opacity: 0, rotate: -3 }}
              transition={{ duration: 0.28, ease: [0.2, 0.8, 0.2, 1] }}
            >
              <CardFrame
                html={side === "q" ? card.question : card.answer}
                css={card.css}
                ord={card.ord}
                side={side}
                typed={typed.current}
                themed={themed}
                onMessage={onFrame}
              />
            </motion.div>
          )}
        </AnimatePresence>
      </div>

      <div className="answer-bar">
        {card && side === "q" && (
          <button className="btn big" style={{ width: "100%" }} onClick={reveal}>
            MOSTRAR RESPOSTA <span className="kbd">· espaço</span>
          </button>
        )}
        {card && side === "a" && (
          <motion.div className="rate-grid" initial={{ y: 16, opacity: 0 }} animate={{ y: 0, opacity: 1 }}>
            {RATINGS.map((r, i) => (
              <button key={r.label} className={`btn ${r.cls}`} onClick={() => rate(i + 1)}>
                {r.label}
                <small>
                  {card.intervals[i]} · {i + 1}
                </small>
              </button>
            ))}
          </motion.div>
        )}
      </div>
    </div>
  );
}
