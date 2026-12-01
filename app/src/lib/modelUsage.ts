import type { Settings } from "./settings";
import type { Language, MeetingSummary, ModelId } from "./types";

/**
 * Which downloaded models this computer uses (Configuració › Models, docs/mockups/models.html):
 * what the settings ask for now, or what a meeting of the last 30 days needed. The meeting
 * language picked right before recording also becomes the default, so one meeting in English
 * mustn't make the Catalan models look unused, nor the other way round.
 */

/** How far back a meeting still counts as using a model. */
export const RECENT_DAYS = 30;

export type ModelGroup = "live" | "final" | "punctuation" | "summary";

/** The groups, in the order they're shown, and their models. */
export const MODEL_GROUPS: { id: ModelGroup; models: ModelId[] }[] = [
  { id: "live", models: ["transcription", "english", "basque"] },
  { id: "final", models: ["whisper-ca", "whisper"] },
  { id: "punctuation", models: ["punctuation"] },
  { id: "summary", models: ["llm"] },
];

/**
 * `needed`: the live model of the meetings' language, which can't be deleted. `used`: what the
 * settings or a recent meeting need. `idle`: neither, with why (a key under settings
 * `models.why`, and what to fill it with).
 */
export type Usage = { state: "needed" } | { state: "used" } | { state: "idle"; why: string; params?: Record<string, string> };

type Inputs = {
  settings: Pick<Settings, "language" | "finalPass" | "punctuate" | "summarize" | "fileSteps" | "coverEngine">;
  /** The meetings in the sidebar: their language and when they were made. */
  meetings: Pick<MeetingSummary, "createdAt" | "language">[];
  /** Whether each model is on this computer (the Catalan Whisper falls back to the turbo). */
  installed: (id: ModelId) => boolean;
  now?: number;
};

const CA = new Set<Language>(["ca", "ca-es"]);
/** The turbo writes Spanish and English, and tells each sentence's language in a mixed meeting. */
const TURBO = new Set<Language>(["es", "en", "ca-es"]);
const CA_ES_LIVE = new Set<Language>(["ca", "es", "ca-es"]);

export function modelUsage({ settings: s, meetings, installed, now = Date.now() }: Inputs): Record<ModelId, Usage> {
  const since = now - RECENT_DAYS * 86_400_000;
  const languages = new Set<Language>([s.language]);
  for (const m of meetings) if (m.language && m.createdAt >= since) languages.add(m.language);
  const any = (set: Set<Language>) => [...languages].some((l) => set.has(l));
  const finalPass = s.finalPass || s.fileSteps.finalPass;
  const punctuate = s.punctuate || s.fileSteps.punctuate;
  const summarize = s.summarize || s.fileSteps.summarize;
  const language = { language: s.language };

  const whisperCa: Usage = !finalPass ? { state: "idle", why: "noFinalPass" } : any(CA) ? { state: "used" } : { state: "idle", why: "language", params: language };
  // In Catalan without the BSC's Whisper, the turbo does it (lib/finalpass.ts).
  const turboForCatalan = any(CA) && !installed("whisper-ca");
  const turbo: Usage = !finalPass
    ? { state: "idle", why: "noFinalPass" }
    : any(TURBO) || turboForCatalan || s.fileSteps.finalPass
      ? { state: "used" }
      : { state: "idle", why: "language", params: language };

  return {
    // The model that's always there: it also records meetings whose language is still downloading.
    transcription: { state: "needed" },
    english: s.language === "en" ? { state: "needed" } : languages.has("en") ? { state: "used" } : { state: "idle", why: "language", params: language },
    basque: s.language === "eu-es" ? { state: "needed" } : languages.has("eu-es") ? { state: "used" } : { state: "idle", why: "language", params: language },
    "whisper-ca": whisperCa,
    whisper: turbo,
    punctuation: !punctuate ? { state: "idle", why: "noPunctuation" } : any(CA) ? { state: "used" } : { state: "idle", why: "language", params: language },
    llm: !summarize
      ? { state: "idle", why: "noSummary" }
      : s.coverEngine === "local"
        ? { state: "used" }
        : { state: "idle", why: "cloudSummary", params: { provider: s.coverEngine } },
  };
}

/** The live model a meeting language needs. */
export const liveModel = (language: Language): ModelId => (language === "en" ? "english" : language === "eu-es" ? "basque" : "transcription");

/** Languages whose meetings use the Catalan and Spanish live model. */
export const usesBaseModel = (language: Language) => CA_ES_LIVE.has(language);
