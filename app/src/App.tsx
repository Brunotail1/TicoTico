import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { motion } from "motion/react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, DeckNode, HomeStats, PackageInfo, Profile } from "./api";
import { player } from "./audio";
import { ProfilePicker } from "./components/Profiles";
import { Mascot } from "./components/Mascot";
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
  const [profiles, setProfiles] = useState<Profile[] | null>(null);
  const [profile, setProfile] = useState<Profile | null>(null);
  const [askProgress, setAskProgress] = useState<{ path: string; info: PackageInfo } | null>(null);
  const pendingFile = useRef<string | null>(null);
  const profileRef = useRef<Profile | null>(null);
  profileRef.current = profile;

  const loadProfiles = useCallback(async () => {
    const v = await api.profiles();
    setProfiles(v.profiles);
  }, []);

  const refresh = useCallback(async () => {
    const [d, s] = await Promise.all([api.deckTree(), api.homeStats()]);
    setDecks(d);
    setStats(s);
  }, []);

  const doImport = useCallback(
    async (path: string, keepProgress: boolean) => {
      const file = path.split(/[\\/]/).pop() ?? path;
      setImportState({ phase: "running", stage: "Abrindo arquivo", fraction: 0, file });
      try {
        const summary = await api.importPackage(path, keepProgress);
        setImportState({ phase: "done", summary });
        await refresh();
      } catch (e) {
        setImportState({ phase: "error", message: String(e) });
      }
    },
    [refresh],
  );

  // Checks the file first: if it carries someone's study history, ask whether to keep it.
  const runImport = useCallback(
    async (path: string) => {
      if (!profileRef.current) {
        pendingFile.current = path;
        return;
      }
      try {
        const info = await api.inspectPackage(path);
        if (info.studied_cards > 0 || info.reviews > 0) setAskProgress({ path, info });
        else doImport(path, false);
      } catch (e) {
        setImportState({ phase: "error", message: String(e) });
      }
    },
    [doImport],
  );

  const pickFile = useCallback(async () => {
    const path = await open({
      multiple: false,
      filters: [{ name: "Baralhos", extensions: ["apkg", "colpkg"] }],
    });
    if (typeof path === "string") runImport(path);
  }, [runImport]);

  useEffect(() => {
    loadProfiles();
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
  }, [loadProfiles, runImport]);

  const pickProfile = useCallback(
    async (p: Profile) => {
      const selected = await api.selectProfile(p.id);
      player.volume = selected.volume;
      setProfile(selected);
      profileRef.current = selected;
      setView({ kind: "home" });
      getCurrentWindow().setTitle(`TicoTico · ${selected.name}`).catch(() => {});
      await refresh();
      const f = pendingFile.current;
      pendingFile.current = null;
      if (f) runImport(f);
    },
    [refresh, runImport],
  );

  const copyFrom = async (p: Profile) => {
    setImportState({ phase: "running", stage: `Copiando os baralhos de ${p.name}`, fraction: 0.3, file: p.name });
    try {
      const summary = await api.copyFromProfile(p.id);
      setImportState({ phase: "done", summary });
      await refresh();
    } catch (e) {
      setImportState({ phase: "error", message: String(e) });
    }
  };

  const switchProfile = () => {
    player.stop();
    setProfile(null);
    profileRef.current = null;
    setSettingsFor(null);
    getCurrentWindow().setTitle("TicoTico").catch(() => {});
    loadProfiles();
  };

  if (!profile) {
    if (!profiles) return null;
    return <ProfilePicker profiles={profiles} onPick={pickProfile} onChanged={loadProfiles} />;
  }

  const study = (d: DeckNode) => setView({ kind: "study", deck: d });
  const goHome = () => {
    setView({ kind: "home" });
    refresh();
  };

  return (
    <div className="layout">
      <Sidebar
        profile={profile}
        onSwitchProfile={switchProfile}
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
          <Home
            otherProfiles={(profiles ?? []).filter((p) => p.id !== profile.id)}
            onCopyFrom={copyFrom}
            decks={decks}
            stats={stats} onStudy={study} onImport={pickFile} onSettings={setSettingsFor} />
        )}
        {view.kind === "study" && (
          <Study key={view.deck.id} deckId={view.deck.id} deckName={view.deck.name} onExit={goHome} onAnswered={refresh} />
        )}
        {view.kind === "add" && <AddCard decks={decks} defaultDeckId={null} onChanged={refresh} />}
        {view.kind === "stats" && <StatsPage decks={decks} profileName={profile.name} />}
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
      {askProgress && (
        <div className="overlay">
          <motion.div className="modal" initial={{ scale: 0.9, opacity: 0 }} animate={{ scale: 1, opacity: 1 }}>
            <div className="row">
              <Mascot size={64} />
              <h2>Este baralho já foi estudado</h2>
            </div>
            <p className="sub">
              O arquivo traz o progresso de quem o exportou: {askProgress.info.studied_cards} cartas estudadas e {askProgress.info.reviews} respostas.
              Se o baralho veio de outra pessoa ou da internet, comece do zero para que as estatísticas de {profile.name} sejam só suas.
            </p>
            <div style={{ display: "grid", gap: 10 }}>
              <button
                className="btn green"
                autoFocus
                onClick={() => {
                  const a = askProgress;
                  setAskProgress(null);
                  doImport(a.path, false);
                }}
              >
                Começar do zero (recomendado)
              </button>
              <button
                className="btn"
                onClick={() => {
                  const a = askProgress;
                  setAskProgress(null);
                  doImport(a.path, true);
                }}
              >
                É meu, manter o progresso
              </button>
              <button className="btn ghost" onClick={() => setAskProgress(null)}>
                Cancelar
              </button>
            </div>
          </motion.div>
        </div>
      )}
      {dragging && <div className="drop-hint">Solte o arquivo .apkg aqui</div>}
    </div>
  );
}
