import { useEffect, useRef } from "react";

import { cn } from "@/lib/utils";

/** Quiet: the bars rest at this height. */
const REST = 0.45;
/** Seconds to rise to a louder level, and to fall back: quick up, slow down, like a VU meter. */
const ATTACK_S = 0.07;
const RELEASE_S = 0.35;

/** The level as heard: decibels, from about −50 dB (silence) to −12 dB (a loud voice), 0 to 1. */
function loudness(rms: number): number {
  if (rms <= 0) return 0;
  const db = 20 * Math.log10(rms);
  return Math.min(1, Math.max(0, (db + 50) / 38));
}

/**
 * The two level bars of the recording pill and the floating indicator (DESIGN.md › Píndola de
 * gravació). They follow the microphone's level, smoothed (quick to rise, slow to fall), with a
 * gentle sway between them as long as there's sound, instead of an animation that starts and
 * stops with every syllable. Drawn on the animation frame, outside React. With "reduce motion",
 * still.
 */
export function LevelBars({ level, barClassName }: { level: number; barClassName: string }) {
  const bars = useRef<(HTMLSpanElement | null)[]>([]);
  const target = useRef(0);
  target.current = loudness(level);

  useEffect(() => {
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    let smooth = 0;
    let last = performance.now();
    let frame = 0;
    const draw = (now: number) => {
      const dt = Math.min(0.1, (now - last) / 1000);
      last = now;
      const goal = target.current;
      const tau = goal > smooth ? ATTACK_S : RELEASE_S;
      smooth += (goal - smooth) * (1 - Math.exp(-dt / tau));
      // Two bars swaying half a cycle apart, more the louder it is.
      const sway = Math.sin(now / 160);
      [sway, -sway].forEach((s, i) => {
        const height = REST + (1 - REST) * smooth * (0.78 + 0.22 * s);
        const bar = bars.current[i];
        if (bar) bar.style.transform = `scaleY(${height.toFixed(3)})`;
      });
      frame = requestAnimationFrame(draw);
    };
    frame = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(frame);
  }, []);

  return (
    <>
      {[0, 1].map((i) => (
        <span
          key={i}
          ref={(el) => {
            bars.current[i] = el;
          }}
          className={cn("origin-center rounded-[2px] bg-mm-recording-level will-change-transform", barClassName)}
          style={{ transform: `scaleY(${REST})` }}
        />
      ))}
    </>
  );
}
