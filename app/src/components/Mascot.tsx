import { motion } from "motion/react";

/** The TicoTico bird. `mood` changes its little animation. */
export function Mascot({ size = 40, mood = "idle" }: { size?: number; mood?: "idle" | "happy" | "busy" }) {
  const anim =
    mood === "happy"
      ? { y: [0, -14, 0], rotate: [0, -8, 8, 0] }
      : mood === "busy"
        ? { rotate: [0, -6, 6, 0] }
        : { y: [0, -2, 0] };
  return (
    <motion.svg
      width={size}
      height={size}
      viewBox="0 0 40 40"
      aria-hidden="true"
      animate={anim}
      transition={{ duration: mood === "idle" ? 2.4 : 0.8, repeat: Infinity, ease: "easeInOut" }}
    >
      <circle cx="20" cy="22" r="14" fill="#C2410C" />
      <circle cx="20" cy="26" r="10" fill="#FDBA74" />
      <circle cx="25" cy="18" r="2.4" fill="#1C1917" />
      <path d="M32 19l6 2-6 2z" fill="#F59E0B" />
      <path d="M10 12c3-6 9-7 12-4" stroke="#7C2D12" strokeWidth="3" fill="none" strokeLinecap="round" />
    </motion.svg>
  );
}
