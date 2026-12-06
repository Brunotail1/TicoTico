import { useEffect, useRef, useState } from "react";
import { api } from "../api";
import { player } from "../audio";

/** Volume slider; the value is saved in the current profile. */
export function Volume() {
  const [vol, setVol] = useState(player.volume);
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const change = (v: number) => {
    setVol(v);
    player.volume = v;
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => api.setVolume(v), 300);
  };
  const muted = vol === 0;
  return (
    <div className="volume" title={`Volume ${Math.round(vol * 100)}%`}>
      <button className="icon-btn" style={{ width: 36, height: 36 }} aria-label={muted ? "Ativar som" : "Silenciar"} onClick={() => change(muted ? 0.6 : 0)}>
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" aria-hidden="true">
          <path d="M4 9v6h4l5 4V5L8 9z" />
          {muted ? <path d="M17 9l5 6M22 9l-5 6" /> : <path d="M16 9a4 4 0 0 1 0 6" />}
          {!muted && vol > 0.5 && <path d="M19 6a8 8 0 0 1 0 12" />}
        </svg>
      </button>
      <input
        type="range"
        min={0}
        max={1}
        step={0.05}
        value={vol}
        aria-label="Volume"
        onChange={(e) => change(Number(e.target.value))}
        style={{ background: `linear-gradient(to right, var(--brand) ${vol * 100}%, var(--line) ${vol * 100}%)` }}
      />
    </div>
  );
}
