import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";

import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { inSentence } from "@/lib/i18n";
import { bytes, useModels } from "@/lib/models";
import { liveModel } from "@/lib/modelUsage";
import type { Language } from "@/lib/types";
import { cn } from "@/lib/utils";

const languageKey = (l: Language) => (l === "ca-es" ? "caEs" : l);

/** A download's progress: a bar and "190 de 500 MB". */
function Download({ language }: { language: Language }) {
  const { t } = useTranslation("start");
  const { t: ts } = useTranslation("settings");
  const models = useModels();
  const id = liveModel(language);
  const status = models.status[id];
  const busy = models.downloading[id];
  const done = status?.installed ? status.bytes : (busy?.done ?? status?.downloaded ?? 0);
  const total = busy?.total || status?.bytes || 1;
  return (
    <div className="rounded-[10px] bg-mm-fill-subtle px-3 py-2.5 text-[12px] text-muted-foreground">
      <span className="font-medium text-foreground">{ts(`modelsTab.names.${id}`)}</span>
      {" · "}
      {status?.installed ? t("missing.arrived") : t("languageDownloading", { done: bytes(done), total: bytes(total) })}
      <div className="mt-1.5 h-1 overflow-hidden rounded-full bg-mm-meter-off" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.floor((done / total) * 100)}>
        <div className="h-full rounded-full bg-mm-toggle-on transition-[width] duration-300" style={{ width: `${(done / total) * 100}%` }} />
      </div>
    </div>
  );
}

/**
 * "Comença a gravar" with a language whose live model isn't here yet (docs/mockups/models.html,
 * step 7). The buttons say the language: record in it now, without live text until the download
 * ends (no meeting is lost to a download); switch to the last language there is; or wait. If the
 * model arrives meanwhile, the first one simply starts recording.
 */
export function MissingLanguageDialog({
  language,
  fallback,
  onRecordWithout,
  onRecordNow,
  onSwitch,
  onClose,
}: {
  language: Language | null;
  /** The last language that's here, to switch to if this one was a mistake. */
  fallback: Language;
  onRecordWithout: () => void;
  onRecordNow: () => void;
  onSwitch: () => void;
  onClose: () => void;
}) {
  const { t } = useTranslation("start");
  const { t: ts } = useTranslation("settings");
  const models = useModels();
  const arrived = !!language && !!models.status[liveModel(language)]?.installed;
  const name = language ? ts(`transcription.languages.${languageKey(language)}`) : "";
  const lower = inSentence(name);
  return (
    <Dialog open={!!language} onOpenChange={(o) => !o && onClose()}>
      <DialogContent showCloseButton={false} className="gap-0 p-[18px] sm:max-w-[420px]">
        <DialogTitle className="text-[14px] font-semibold">{arrived ? t("missing.titleArrived", { language: name }) : t("missing.title", { language: name })}</DialogTitle>
        <DialogDescription className="mt-1.5 text-[12px] leading-snug text-muted-foreground">{arrived ? t("missing.textArrived") : t("missing.text", { language: lower })}</DialogDescription>
        {language && (
          <div className="mt-3">
            <Download language={language} />
          </div>
        )}
        <div className="mt-4 flex flex-wrap items-center justify-end gap-2">
          <button type="button" onClick={onClose} className="h-7 rounded-[7px] px-2.5 text-[13px] text-muted-foreground hover:bg-muted">
            {t("missing.wait")}
          </button>
          {!arrived && (
            <button type="button" onClick={onSwitch} className="h-7 rounded-[7px] border border-border px-3 text-[13px] hover:bg-muted">
              {t("missing.switch", { language: inSentence(ts(`transcription.languages.${languageKey(fallback)}`)) })}
            </button>
          )}
          <button
            type="button"
            onClick={arrived ? onRecordNow : onRecordWithout}
            className="h-7 rounded-[7px] bg-mm-accent px-3.5 text-[13px] font-semibold text-mm-on-accent hover:opacity-90"
          >
            {arrived ? t("missing.recordNow") : t("missing.record", { language: lower })}
          </button>
        </div>
        {!arrived && <p className="mt-2 text-right text-[11px] text-muted-foreground">{t("missing.recordHint")}</p>}
      </DialogContent>
    </Dialog>
  );
}

/** Seconds to rise and to fall back, as the level bars (LevelBars.tsx). */
const ATTACK_S = 0.07;
const RELEASE_S = 0.45;
const BARS = 38;

/**
 * The sound of the meeting as a moving wave, while there's no live text: the proof that it's
 * recording. Follows the microphone's level, smoothed; still with "reduce motion".
 */
function Waveform({ level }: { level: number }) {
  const bars = useRef<(HTMLSpanElement | null)[]>([]);
  const target = useRef(0);
  target.current = level <= 0 ? 0 : Math.min(1, Math.max(0, (20 * Math.log10(level) + 50) / 38));
  useEffect(() => {
    const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
    let smooth = 0;
    let last = performance.now();
    let frame = 0;
    const draw = (now: number) => {
      const dt = Math.min(0.1, (now - last) / 1000);
      last = now;
      const goal = target.current;
      smooth += (goal - smooth) * (1 - Math.exp(-dt / (goal > smooth ? ATTACK_S : RELEASE_S)));
      const t = still ? 0 : now / 600;
      bars.current.forEach((bar, i) => {
        if (!bar) return;
        const shape = Math.abs(Math.sin(i * 0.55 + t)) * Math.abs(Math.cos(i * 0.21 - t * 0.7));
        bar.style.transform = `scaleY(${(0.12 + 0.88 * (still ? 0.5 : smooth) * (0.35 + 0.65 * shape)).toFixed(3)})`;
      });
      if (!still) frame = requestAnimationFrame(draw);
    };
    frame = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(frame);
  }, []);
  return (
    <div className="flex h-12 items-center justify-center gap-[3px]" aria-hidden>
      {Array.from({ length: BARS }, (_, i) => (
        <span
          key={i}
          ref={(el) => {
            bars.current[i] = el;
          }}
          className="h-12 w-1 origin-center rounded-[2px] bg-mm-text-tertiary will-change-transform"
          style={{ transform: "scaleY(0.12)" }}
        />
      ))}
    </div>
  );
}

/**
 * The meeting's window while it records without live text (docs/mockups/models.html, step 8):
 * the wave, what's going on, and the download. Notes and screenshots work as always.
 */
export function RecordingWithoutText({ language, level, className }: { language: Language; level: number; className?: string }) {
  const { t } = useTranslation("start");
  const { t: ts } = useTranslation("settings");
  const models = useModels();
  const arrived = !!models.status[liveModel(language)]?.installed;
  const name = inSentence(ts(`transcription.languages.${languageKey(language)}`));
  return (
    <div className={cn("mx-auto flex max-w-[420px] flex-col items-center px-6 pt-16 text-center", className)} role="status">
      <Waveform level={level} />
      <h2 className="mt-5 text-[16px] font-semibold">{t("without.title")}</h2>
      <p className="mt-1 text-[13px] leading-snug text-muted-foreground">{arrived ? t("without.arrived", { language: name }) : t("without.text", { language: name })}</p>
      <div className="mt-4 w-[300px] text-left">
        <Download language={language} />
      </div>
    </div>
  );
}
