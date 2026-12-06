import { open } from "@tauri-apps/plugin-dialog";
import { api } from "../api";
import { speak } from "../audio";

const IMAGE_EXT = ["png", "jpg", "jpeg", "gif", "webp", "svg"];
const AUDIO_EXT = ["mp3", "ogg", "wav", "m4a", "opus"];

/** A note field with buttons to attach an image or audio file and to hear the text. */
export function FieldEditor({
  id,
  label,
  value,
  onChange,
  speakable,
}: {
  id: string;
  label: string;
  value: string;
  onChange: (v: string) => void;
  speakable?: boolean;
}) {
  const attach = async (kind: "image" | "audio") => {
    const path = await open({
      multiple: false,
      filters: [{ name: kind === "image" ? "Imagens" : "Áudios", extensions: kind === "image" ? IMAGE_EXT : AUDIO_EXT }],
    });
    if (typeof path !== "string") return;
    const name = await api.addMediaFile(path);
    const tag = kind === "image" ? `<img src="${name}">` : `[sound:${name}]`;
    onChange(value ? `${value} ${tag}` : tag);
  };
  const plain = value.replace(/<[^>]*>/g, " ").replace(/\[sound:[^\]]*\]/g, " ").trim();
  return (
    <div className="field">
      <div className="row" style={{ justifyContent: "space-between" }}>
        <label htmlFor={id}>{label}</label>
        <div className="row" style={{ gap: 6 }}>
          <button type="button" className="chip" onClick={() => attach("image")}>
            + Imagem
          </button>
          <button type="button" className="chip" onClick={() => attach("audio")}>
            + Áudio
          </button>
          {speakable && (
            <button type="button" className="chip" onClick={() => speak(plain, "en_US", 1)} disabled={!plain}>
              Ouvir
            </button>
          )}
        </div>
      </div>
      <textarea id={id} value={value} onChange={(e) => onChange(e.target.value)} />
    </div>
  );
}
