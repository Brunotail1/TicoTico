import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { api, DeckNode, HomeStats } from "./api";
import { Sidebar } from "./components/Sidebar";
import { Home } from "./components/Home";
import { Study } from "./components/Study";
import { AddCard } from "./components/AddCard";
import { StatsPage } from "./components/StatsPage";
import { BrowsePage } from "./components/BrowsePage";
import { DeckSettings } from "./components/DeckSettings";
import { ImportOverlay, ImportState } from "./components/ImportOverlay";

type View = { kind: "home" } | { kind: "study"; deck: DeckNode } | { kind: "add" } | { kind: "stats" } | { kind: "browse" };

const isPackage = (p: string) => /\.(apkg|colpkg)$/i.test(p);

export default function App() {
  const [decks, setDecks] = useState<DeckNode[]>([]);
  const [stats, setStats] = useState<HomeStats | null>(null);
  const [view, setView] = useState<View>({ kind: "home" });
  const [importState, setImportState] = useState<ImportState | null>(null);
  const [settingsFor, setSettingsFor] = useState<DeckNode | null>(null);
  const [dragging, setDragging] = useState(false);

  const refresh = useCallback(async () => {
    const [d, s] = await Promise.all([api.deckTree(), api.homeStats()]);
    setDecks(d);
    setStats(s);
  }, []);

  const runImport = useCallback(
    async (path: string) => {
      const file = path.split(/[\\/]/).pop() ?? path;
      setImportState({ phase: "running", stage: "Abrindo arquivo", fraction: 0, file });
      try {
        const summary = await api.importPackage(path);
        setImportState({ phase: "done", summary });
        await refresh();
      } catch (e) {
        setImportState({ phase: "error", message: String(e) });
      }
    },
    [refresh],
  );

  const pickFile = useCallback(async () => {
    const path = await open({
      multiple: false,
      filters: [{ name: "Baralhos", extensions: ["apkg", "colpkg"] }],
    });
    if (typeof path === "string") runImport(path);
  }, [runImport]);

  useEffect(() => {
    refresh();
    api.takeStartupFile().then((p) => {
      if (p) runImport(p);
    });
    const unlisteners = [
      listen<{ stage: string; fraction: number }>("import-progress", (e) =>
        setImportState((s) => (s && s.phase === "running" ? { ...s, ...e.payload } : s)),
      ),
      listen<string>("open-package", (e) => runImport(e.payload)),
      getCurrentWebview().onDragDropEvent((e) => {
        if (e.payload.type === "over" || e.payload.type === "enter") setDragging(true);
        else if (e.payload.type === "leave") setDragging(false);
        else if (e.payload.type === "drop") {
          setDragging(false);
          const p = e.payload.paths.find(isPackage);
          if (p) runImport(p);
        }
      }),
    ];
    return () => {
      unlisteners.forEach((u) => u.then((f) => f()));
    };
  }, [refresh, runImport]);

  const study = (d: DeckNode) => setView({ kind: "study", deck: d });
  const goHome = () => {
    setView({ kind: "home" });
    refresh();
  };

  return (
    <div className="layout">
      <Sidebar
        decks={decks}
        stats={stats}
        activeId={view.kind === "study" ? view.deck.id : null}
        onHome={goHome}
        onStudy={study}
        onImport={pickFile}
        onAdd={() => setView({ kind: "add" })}
        current={view.kind}
        onNav={(kind) => setView({ kind } as View)}
      />
      <main className="main">
        {view.kind === "home" && (
          <Home decks={decks} stats={stats} onStudy={study} onImport={pickFile} onSettings={setSettingsFor} />
        )}
        {view.kind === "study" && (
          <Study key={view.deck.id} deckId={view.deck.id} deckName={view.deck.name} onExit={goHome} onAnswered={refresh} />
        )}
        {view.kind === "add" && <AddCard decks={decks} defaultDeckId={null} onChanged={refresh} />}
        {view.kind === "stats" && <StatsPage decks={decks} />}
        {view.kind === "browse" && <BrowsePage decks={decks} onChanged={refresh} />}
      </main>
      {settingsFor && (
        <DeckSettings
          deck={settingsFor}
          onClose={(changed) => {
            setSettingsFor(null);
            if (changed) refresh();
          }}
        />
      )}
      {importState && (
        <ImportOverlay
          state={importState}
          onClose={() => {
            setImportState(null);
            setView({ kind: "home" });
          }}
        />
      )}
      {dragging && <div className="drop-hint">Solte o arquivo .apkg aqui</div>}
    </div>
  );
}
