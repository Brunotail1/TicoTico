import { useEffect, useMemo, useRef } from "react";
import { mediaBase } from "../api";
import font600 from "@fontsource/nunito/files/nunito-latin-600-normal.woff2?inline";
import font800 from "@fontsource/nunito/files/nunito-latin-800-normal.woff2?inline";

export type FrameMessage =
  | { type: "play"; av: string }
  | { type: "key"; key: string }
  | { type: "typed"; value: string };

const BASE_CSS = `
html, body { margin: 0; padding: 0; min-height: 100%; }
body { padding: 28px 32px; box-sizing: border-box; overflow-wrap: anywhere; }
img { max-width: 100%; height: auto; border-radius: 12px; }
hr#answer { border: 0; border-top: 2px dashed #fed7aa; margin: 20px 0; }
.replay-button {
  display: inline-flex; vertical-align: middle; width: 48px; height: 48px; margin: 4px; border: 0; border-radius: 50%;
  background: #c2410c url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='white' stroke-width='2.4' stroke-linecap='round'%3E%3Cpath d='M4 9v6h4l5 4V5L8 9z'/%3E%3Cpath d='M16 9a4 4 0 0 1 0 6'/%3E%3Cpath d='M19 6a8 8 0 0 1 0 12'/%3E%3C/svg%3E") center / 24px no-repeat;
  box-shadow: 0 4px 0 #9a3412; cursor: pointer; transition: transform .12s;
}
.replay-button:hover { transform: translateY(-2px); }
.replay-button:active { transform: translateY(3px); box-shadow: none; }
#typeans {
  font: inherit; font-size: 22px; width: min(460px, 90%); padding: 12px 16px; margin: 12px auto; display: block;
  border: 2px solid #fed7aa; border-radius: 14px; text-align: center; outline: none; background: #fff7ed; color: #1c1917;
}
#typeans:focus { border-color: #c2410c; background: #fff; }
.tt-compare { display: flex; flex-direction: column; align-items: center; gap: 4px; margin: 12px 0; font-size: 22px; font-weight: 700; }
.tt-ok { color: #15803d; } .tt-bad { color: #b91c1c; text-decoration: line-through; } .tt-arrow { color: #78716c; font-size: 16px; }
details.hint { display: inline-block; margin: 6px; } details.hint summary { cursor: pointer; color: #9a3412; font-weight: 700; }
.tt-missing { color: #b91c1c; font-size: 14px; }
`;

/** Repaints any deck with the TicoTico look; deck layout and sizes stay. */
const THEME_CSS = `
@font-face { font-family: TTNunito; src: url(${font600}) format("woff2"); font-weight: 400 600; }
@font-face { font-family: TTNunito; src: url(${font800}) format("woff2"); font-weight: 700 900; }
html, body, body.card {
  background: #ffffff !important; color: #1c1917 !important;
  font-family: TTNunito, "Segoe UI", system-ui, sans-serif !important;
}
body :where(*:not(.replay-button):not(#typeans)) {
  color: inherit !important; background-color: transparent !important; background-image: none !important;
  font-family: inherit !important; text-shadow: none !important; border-color: #fed7aa !important;
}
body hr { border: 0 !important; border-top: 2px dashed #fed7aa !important; margin: 18px 0 !important; }
body b:not(#tt), body strong:not(#tt), body .cloze:not(#tt) { color: #c2410c !important; }
body i:not(#tt), body em:not(#tt) { color: #57534e !important; }
body .tt-ok:not(#tt) { color: #15803d !important; }
body .tt-bad:not(#tt) { color: #b91c1c !important; }
body .tt-arrow:not(#tt) { color: #78716c !important; }
body img { box-shadow: 0 4px 0 #fed7aa; }
`;

const BRIDGE = `
(function () {
  var send = function (m) { m.__tt = 1; parent.postMessage(m, "*"); };
  window.pycmd = function () {}; window.bridgeCommand = function () {};
  document.addEventListener("click", function (e) {
    var b = e.target.closest && e.target.closest(".replay-button");
    if (b) { e.preventDefault(); send({ type: "play", av: b.dataset.av }); }
  });
  document.addEventListener("keydown", function (e) {
    var t = e.target.tagName;
    if (t === "INPUT" || t === "TEXTAREA") {
      if (e.key === "Enter") { e.preventDefault(); send({ type: "key", key: "Enter" }); }
      return;
    }
    if (e.key === " ") e.preventDefault();
    send({ type: "key", key: e.key });
  });
  var esc = function (s) { var d = document.createElement("div"); d.textContent = s; return d.innerHTML; };
  var norm = function (s) { return (s || "").trim().replace(/\\s+/g, " ").toLowerCase(); };
  document.querySelectorAll(".tt-typeans").forEach(function (el) {
    if (SIDE === "q") {
      var i = document.createElement("input");
      i.id = "typeans"; i.autocomplete = "off"; i.spellcheck = false; i.placeholder = "Digite a resposta";
      i.addEventListener("input", function () { send({ type: "typed", value: i.value }); });
      el.replaceWith(i);
      setTimeout(function () { i.focus(); }, 60);
    } else {
      var exp = el.dataset.expected || "";
      var d = document.createElement("div");
      d.className = "tt-compare";
      if (!TYPED) d.innerHTML = '<span class="tt-ok">' + esc(exp) + "</span>";
      else if (norm(TYPED) === norm(exp)) d.innerHTML = '<span class="tt-ok">' + esc(exp) + " \\u2713</span>";
      else d.innerHTML = '<span class="tt-bad">' + esc(TYPED) + '</span><span class="tt-arrow">\\u2193</span><span class="tt-ok">' + esc(exp) + "</span>";
      el.replaceWith(d);
    }
  });
  if (SIDE === "a") {
    var a = document.getElementById("answer");
    if (a) setTimeout(function () { a.scrollIntoView({ block: "start", behavior: "smooth" }); }, 50);
  }
})();
`;

function buildDoc(html: string, css: string, ord: number, side: "q" | "a", typed: string, themed: boolean) {
  const safeTyped = JSON.stringify(typed).replace(/</g, "\\u003c");
  return `<!doctype html><html><head><meta charset="utf-8"><base href="${mediaBase}">
<style>${BASE_CSS}</style><style>${css}</style>${themed ? `<style>${THEME_CSS}</style>` : ""}</head>
<body class="card card${ord + 1}">${html}
<script>var SIDE=${JSON.stringify(side)};var TYPED=${safeTyped};${BRIDGE}</script></body></html>`;
}

/**
 * Shows one side of a card in a sandboxed frame: deck HTML, CSS and scripts run
 * there without access to the app.
 */
export function CardFrame({
  html,
  css,
  ord,
  side,
  typed,
  themed,
  onMessage,
}: {
  html: string;
  css: string;
  ord: number;
  side: "q" | "a";
  typed: string;
  themed: boolean;
  onMessage: (m: FrameMessage) => void;
}) {
  const ref = useRef<HTMLIFrameElement>(null);
  const handler = useRef(onMessage);
  handler.current = onMessage;
  const doc = useMemo(() => buildDoc(html, css, ord, side, typed, themed), [html, css, ord, side, themed]); // eslint-disable-line

  useEffect(() => {
    const listen = (e: MessageEvent) => {
      if (e.source !== ref.current?.contentWindow || !e.data || e.data.__tt !== 1) return;
      handler.current(e.data as FrameMessage);
    };
    window.addEventListener("message", listen);
    return () => window.removeEventListener("message", listen);
  }, []);

  useEffect(() => {
    // give keyboard focus to the card so shortcuts work right away
    const t = setTimeout(() => ref.current?.focus(), 80);
    return () => clearTimeout(t);
  }, [doc]);

  return <iframe ref={ref} title="Carta" sandbox="allow-scripts" srcDoc={doc} />;
}
