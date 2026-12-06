import { AvTag, mediaBase } from "./api";

/** Plays deck audio and text-to-speech, one tag after another. */
class Player {
  private audio: HTMLAudioElement | null = null;
  private token = 0;
  private vol = 0.6;

  get volume() {
    return this.vol;
  }
  set volume(v: number) {
    this.vol = Math.min(1, Math.max(0, v));
    if (this.audio) this.audio.volume = this.vol;
  }

  stop() {
    this.token++;
    if (this.audio) {
      this.audio.pause();
      this.audio = null;
    }
    if ("speechSynthesis" in window) speechSynthesis.cancel();
  }

  async play(tags: AvTag[]) {
    this.stop();
    const token = this.token;
    for (const tag of tags) {
      if (token !== this.token) return;
      try {
        if (tag.kind === "sound") await this.playFile(tag.file, token);
        else await speak(tag.text, tag.lang, tag.speed, this.vol);
      } catch {
        /* a missing file shouldn't stop the rest */
      }
    }
  }

  private playFile(file: string, token: number) {
    return new Promise<void>((resolve) => {
      if (token !== this.token) return resolve();
      const a = new Audio(mediaBase + encodeURIComponent(file));
      a.volume = this.vol;
      this.audio = a;
      a.onended = () => resolve();
      a.onerror = () => resolve();
      a.play().catch(() => resolve());
    });
  }
}

function speak(text: string, lang: string, speed: number, volume?: number) {
  return new Promise<void>((resolve) => {
    if (!("speechSynthesis" in window) || !text.trim()) return resolve();
    const u = new SpeechSynthesisUtterance(text);
    const bcp = (lang || "en_US").replace("_", "-");
    u.lang = bcp;
    u.rate = speed || 1;
    u.volume = volume ?? player.volume;
    const voice =
      speechSynthesis.getVoices().find((v) => v.lang === bcp) ??
      speechSynthesis.getVoices().find((v) => v.lang.startsWith(bcp.slice(0, 2)));
    if (voice) u.voice = voice;
    u.onend = () => resolve();
    u.onerror = () => resolve();
    speechSynthesis.speak(u);
  });
}

export const player = new Player();
export { speak };
