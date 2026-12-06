import { useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { api, Profile, PROFILE_COLORS } from "../api";
import { Mascot } from "./Mascot";

export function Avatar({ profile, size = 44 }: { profile: Pick<Profile, "name" | "color">; size?: number }) {
  const initial = profile.name.trim().charAt(0).toUpperCase() || "?";
  return (
    <span
      className="avatar"
      aria-hidden="true"
      style={{ width: size, height: size, background: profile.color, fontSize: size * 0.46, boxShadow: `0 ${size / 12}px 0 rgba(0,0,0,.18)` }}
    >
      {initial}
    </span>
  );
}

function ProfileForm({
  initial,
  onDone,
  onCancel,
  onDelete,
}: {
  initial?: Profile;
  onDone: (p: Profile) => void;
  onCancel?: () => void;
  onDelete?: () => void;
}) {
  const [name, setName] = useState(initial?.name ?? "");
  const [color, setColor] = useState(initial?.color ?? PROFILE_COLORS[0]);
  const [error, setError] = useState<string | null>(null);
  const [confirm, setConfirm] = useState(false);
  const save = async () => {
    try {
      const p = initial ? await api.updateProfile(initial.id, name, color) : await api.createProfile(name, color);
      onDone(p);
    } catch (e) {
      setError(String(e));
    }
  };
  return (
    <motion.form
      className="modal"
      initial={{ scale: 0.92, opacity: 0 }}
      animate={{ scale: 1, opacity: 1 }}
      onSubmit={(e) => {
        e.preventDefault();
        save();
      }}
    >
      <div className="row">
        <Avatar profile={{ name: name || "?", color }} size={64} />
        <h2>{initial ? "Editar perfil" : "Novo perfil"}</h2>
      </div>
      <div className="field">
        <label htmlFor="pname">Nome</label>
        <input id="pname" autoFocus maxLength={30} placeholder="Ex.: Bruno" value={name} onChange={(e) => setName(e.target.value)} />
      </div>
      <div className="field">
        <span style={{ fontWeight: 800, fontSize: 15 }}>Cor</span>
        <div className="row" role="radiogroup" aria-label="Cor do perfil" style={{ flexWrap: "wrap" }}>
          {PROFILE_COLORS.map((c) => (
            <button
              key={c}
              type="button"
              role="radio"
              aria-checked={c === color}
              aria-label={`Cor ${c}`}
              className="swatch"
              style={{ background: c, outline: c === color ? `3px solid ${c}` : "none" }}
              onClick={() => setColor(c)}
            />
          ))}
        </div>
      </div>
      {error && <span style={{ color: "var(--red-dark)", fontWeight: 800 }}>{error}</span>}
      <div className="row" style={{ justifyContent: "space-between" }}>
        {onDelete ? (
          confirm ? (
            <button type="button" className="btn red" onClick={onDelete}>
              Apagar perfil e progresso
            </button>
          ) : (
            <button type="button" className="btn ghost" onClick={() => setConfirm(true)}>
              Apagar
            </button>
          )
        ) : (
          <span />
        )}
        <div className="row">
          {onCancel && (
            <button type="button" className="btn ghost" onClick={onCancel}>
              Cancelar
            </button>
          )}
          <button type="submit" className="btn green">
            {initial ? "Salvar" : "Criar perfil"}
          </button>
        </div>
      </div>
    </motion.form>
  );
}

/** Full-screen "who is studying?" picker shown when the app opens. */
export function ProfilePicker({ profiles, onPick, onChanged }: { profiles: Profile[]; onPick: (p: Profile) => void; onChanged: () => void }) {
  const [form, setForm] = useState<{ mode: "new" } | { mode: "edit"; profile: Profile } | null>(profiles.length ? null : { mode: "new" });
  const [manage, setManage] = useState(false);

  return (
    <div className="picker">
      <motion.div className="picker-inner" initial={{ y: 20, opacity: 0 }} animate={{ y: 0, opacity: 1 }}>
        <Mascot size={96} mood="happy" />
        <h1>{profiles.length ? "Quem vai estudar?" : "Bem-vindo ao TicoTico!"}</h1>
        {profiles.length === 0 && <p className="sub">Crie o seu perfil. Cada pessoa tem os próprios baralhos, progresso e estatísticas.</p>}
        <div className="picker-grid">
          {profiles.map((p, i) => (
            <motion.button
              key={p.id}
              className="picker-card"
              initial={{ y: 16, opacity: 0 }}
              animate={{ y: 0, opacity: 1 }}
              transition={{ delay: i * 0.06 }}
              whileHover={{ y: -6 }}
              whileTap={{ scale: 0.95 }}
              onClick={() => (manage ? setForm({ mode: "edit", profile: p }) : onPick(p))}
            >
              <Avatar profile={p} size={96} />
              <span className="picker-name">{p.name}</span>
              {manage && <span className="hint">editar</span>}
            </motion.button>
          ))}
          {profiles.length > 0 && (
            <motion.button className="picker-card" whileHover={{ y: -6 }} whileTap={{ scale: 0.95 }} onClick={() => setForm({ mode: "new" })}>
              <span className="avatar add" style={{ width: 96, height: 96 }} aria-hidden="true">
                +
              </span>
              <span className="picker-name">Novo perfil</span>
            </motion.button>
          )}
        </div>
        {profiles.length > 0 && (
          <button className="btn ghost" onClick={() => setManage((m) => !m)}>
            {manage ? "Pronto" : "Gerenciar perfis"}
          </button>
        )}
      </motion.div>
      <AnimatePresence>
        {form && (
          <div className="overlay">
            <ProfileForm
              key={form.mode === "edit" ? form.profile.id : "new"}
              initial={form.mode === "edit" ? form.profile : undefined}
              onCancel={profiles.length ? () => setForm(null) : undefined}
              onDelete={
                form.mode === "edit"
                  ? async () => {
                      await api.deleteProfile(form.profile.id);
                      setForm(null);
                      onChanged();
                    }
                  : undefined
              }
              onDone={(p) => {
                setForm(null);
                onChanged();
                if (form.mode === "new") onPick(p);
              }}
            />
          </div>
        )}
      </AnimatePresence>
    </div>
  );
}
