import { Check, ChevronDown, FileText, Globe, User, Users } from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";

import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Switch } from "@/components/ui/switch";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { finalModels } from "@/lib/finalpass";
import i18n from "@/lib/i18n";
import { bytes, downloadQueue, getModels, useModels } from "@/lib/models";
import { liveModel } from "@/lib/modelUsage";
import { readSettings } from "@/lib/settings";
import type { Language } from "@/lib/types";
import { cn } from "@/lib/utils";

/** The meeting languages, in the order they're offered (settings.json `transcription.languages`). */
export const MEETING_LANGUAGES: { value: Language; key: string }[] = [
  { value: "ca", key: "ca" },
  { value: "es", key: "es" },
  { value: "ca-es", key: "caEs" },
  { value: "en", key: "en" },
  { value: "eu-es", key: "euEs" },
];

/** What can be chosen right before recording; it also becomes the default (Settings). */
export type StartChoice = { language: Language; roomSpeakers: boolean };

const chip =
  "inline-flex h-6 min-w-0 items-center gap-1 rounded-md px-1.5 text-[12px] text-text-secondary hover:bg-muted hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring data-[state=open]:bg-muted";

/**
 * A choice made before recording, as a real control (docs/mockups/models.html, step 5): border,
 * icon, the value in medium weight. Many people didn't see the old grey text was a menu.
 */
const field =
  "inline-flex min-w-0 items-center gap-1.5 rounded-[7px] bg-background text-foreground shadow-[inset_0_0_0_1px_var(--mm-separator),0_1px_2px_rgb(0_0_0/0.05)] hover:bg-mm-fill-subtle focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring data-[state=open]:shadow-[inset_0_0_0_1.5px_var(--mm-text-primary)]";

/** Meeting languages still in beta: the menu says so (Basque, docs/ROADMAP.md › Euskera). */
const BETA = new Set<Language>(["eu-es"]);

/** "Beta", beside a meeting language that's still being tried out. */
function BetaBadge({ className }: { className?: string }) {
  const { t } = useTranslation("start");
  return (
    <span className={cn("shrink-0 rounded-[4px] px-1.5 py-px text-[10px] font-semibold text-muted-foreground shadow-[inset_0_0_0_1px_var(--mm-separator)]", className)}>
      {t("beta")}
    </span>
  );
}

const languageKey = (l: Language) => (MEETING_LANGUAGES.find((m) => m.value === l) ?? MEETING_LANGUAGES[2]).key;

/**
 * Downloads a meeting language's live model, and its Whisper if the review is on (in the
 * settings); then says so, with "Tria-la". Lives outside the menu: it goes on once it's closed.
 */
export async function downloadLanguage(language: Language, onChoose: () => void) {
  const status = getModels().status;
  const wanted = [liveModel(language), ...(readSettings().finalPass ? finalModels(language) : [])].filter(
    (id) => status[id] && !status[id]!.installed && status[id]!.downloadable,
  );
  if (!(await downloadQueue(wanted))) return;
  const name = i18n.t(`settings:transcription.languages.${languageKey(language)}`);
  toast(i18n.t("start:languageReady", { language: name }), { action: { label: i18n.t("start:chooseIt"), onClick: onChoose } });
}

/** The meeting languages whose live model is here, and the ones still to download. */
function useLanguages() {
  const models = useModels();
  const ready = (l: Language) => !!models.status[liveModel(l)]?.installed;
  return {
    models,
    ready: MEETING_LANGUAGES.filter((l) => ready(l.value)),
    missing: MEETING_LANGUAGES.filter((l) => !ready(l.value) && models.status[liveModel(l.value)]),
  };
}

/** The items of a language menu: those that are here, then those to download, each with its size and "Descarrega". */
function LanguageItems({ value, onChange }: { value: Language; onChange: (l: Language) => void }) {
  const { t } = useTranslation("start");
  const { t: ts } = useTranslation("settings");
  const { models, ready, missing } = useLanguages();
  return (
    <>
      <DropdownMenuRadioGroup value={value} onValueChange={(v) => onChange(v as Language)}>
        {ready.map((l) => (
          <DropdownMenuRadioItem key={l.value} value={l.value} className="text-[13px]">
            {ts(`transcription.languages.${l.key}`)}
            {BETA.has(l.value) && <BetaBadge className="ml-auto" />}
          </DropdownMenuRadioItem>
        ))}
      </DropdownMenuRadioGroup>
      {ready.length > 0 && missing.length > 0 && <DropdownMenuSeparator />}
      {missing.map((l) => {
        const id = liveModel(l.value);
        const status = models.status[id]!;
        const busy = models.downloading[id] ?? (models.queued.includes(id) ? { done: 0, total: status.bytes } : null);
        // Its own value can be chosen too: starting then offers to record without live text (App).
        const chosen = value === l.value;
        return (
          <DropdownMenuItem
            key={l.value}
            className="flex items-start gap-2 text-[13px]"
            onSelect={(e) => {
              e.preventDefault();
              if (!busy && status.downloadable) void downloadLanguage(l.value, () => onChange(l.value));
            }}
          >
            <span className="flex w-4 shrink-0 justify-center pt-0.5">{chosen && <Check className="size-3.5" aria-hidden />}</span>
            <span className="flex min-w-0 flex-1 flex-col">
              <span className="flex items-center gap-1.5">
                {ts(`transcription.languages.${l.key}`)}
                {BETA.has(l.value) && <BetaBadge />}
              </span>
              <span className="text-[11px] text-muted-foreground">
                {busy ? t("languageDownloading", { done: bytes(busy.done), total: bytes(busy.total || status.bytes) }) : t("languageMissing", { size: bytes(status.bytes) })}
              </span>
              {busy && (
                <span className="mt-1 h-[3px] overflow-hidden rounded-full bg-mm-meter-off" aria-hidden>
                  <span className="block h-full bg-mm-toggle-on" style={{ width: `${(busy.done / (busy.total || status.bytes || 1)) * 100}%` }} />
                </span>
              )}
            </span>
            {!busy && status.downloadable && (
              <span className="shrink-0 self-center rounded-[5px] px-1.5 py-0.5 text-[11px] font-medium shadow-[inset_0_0_0_1px_var(--mm-separator)]">{t("download")}</span>
            )}
          </DropdownMenuItem>
        );
      })}
    </>
  );
}

/**
 * Where there's little room (the sidebar): the language as a control the width of the column, and
 * beside it the people at the microphone as an icon with a number (1, or + with more people).
 */
export function StartOptionsCompact({ value, onChange, className }: { value: StartChoice; onChange: (change: Partial<StartChoice>) => void; className?: string }) {
  const { t } = useTranslation("start");
  const { t: ts } = useTranslation("settings");
  const language = ts(`transcription.languages.${languageKey(value.language)}`);
  return (
    <div className={cn("flex gap-1.5", className)}>
      <DropdownMenu>
        <DropdownMenuTrigger className={cn(field, "h-[26px] flex-1 px-2 text-[12px]")} aria-label={t("languageLabel", { language })}>
          <Globe className="size-3.5 shrink-0 text-muted-foreground" aria-hidden />
          <span className="flex-1 truncate text-left">{language}</span>
          <ChevronDown className="size-3 shrink-0 text-muted-foreground" aria-hidden />
        </DropdownMenuTrigger>
        <DropdownMenuContent align="start" className="w-72">
          <DropdownMenuLabel className="text-[11px] font-medium text-muted-foreground">{t("languageGroup")}</DropdownMenuLabel>
          <LanguageItems value={value.language} onChange={(language) => onChange({ language })} />
        </DropdownMenuContent>
      </DropdownMenu>
      <RoomMenu value={value.roomSpeakers} onChange={(roomSpeakers) => onChange({ roomSpeakers })} compact />
    </div>
  );
}

/**
 * Before a "start recording" button (docs/mockups/models.html, step 5): the meeting's language and
 * whether there are more people at the microphone, each with its label above. They're read first,
 * then the button. One click still starts with the last ones.
 */
export function StartOptions({ value, onChange, className }: { value: StartChoice; onChange: (change: Partial<StartChoice>) => void; className?: string }) {
  const { t } = useTranslation("start");
  return (
    <div className={cn("flex min-w-0 items-end gap-2", className)}>
      <label className="flex min-w-0 flex-col items-start gap-1">
        <span className="pl-0.5 text-[11px] text-muted-foreground">{t("languageGroup")}</span>
        <LanguageMenu value={value.language} onChange={(language) => onChange({ language })} />
      </label>
      <label className="flex min-w-0 flex-col items-start gap-1">
        <span className="pl-0.5 text-[11px] text-muted-foreground">{t("roomGroup")}</span>
        <RoomMenu value={value.roomSpeakers} onChange={(roomSpeakers) => onChange({ roomSpeakers })} bordered />
      </label>
      <span className="sr-only">{t("hint")}</span>
    </div>
  );
}

export function LanguageMenu({ value, onChange }: { value: Language; onChange: (l: Language) => void }) {
  const { t } = useTranslation("start");
  const { t: ts } = useTranslation("settings");
  const name = ts(`transcription.languages.${languageKey(value)}`);
  return (
    <DropdownMenu>
      <DropdownMenuTrigger className={cn(field, "h-[30px] pr-2 pl-2.5 text-[13px] font-medium")} aria-label={t("languageLabel", { language: name })}>
        <Globe className="size-3.5 shrink-0 text-muted-foreground" aria-hidden />
        <span className="truncate">{name}</span>
        <ChevronDown className="size-3 shrink-0 text-muted-foreground" aria-hidden />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="w-72">
        <LanguageItems value={value} onChange={onChange} />
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/**
 * People at the microphone. `bordered`: as a control (start screen); `compact`: an icon and a
 * number in the sidebar; otherwise the quiet chip of the recording toolbar.
 */
export function RoomMenu({ value, onChange, className, bordered, compact }: { value: boolean; onChange: (room: boolean) => void; className?: string; bordered?: boolean; compact?: boolean }) {
  const { t } = useTranslation("start");
  const Icon = value ? Users : User;
  const label = t("roomLabel", { value: value ? t("room") : t("alone") });
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        className={cn(compact ? cn(field, "h-[26px] shrink-0 px-1.5 text-[12px]") : bordered ? cn(field, "h-[30px] pr-2 pl-2.5 text-[13px] font-medium") : chip, className)}
        aria-label={label}
        title={compact ? label : undefined}
      >
        <Icon className={cn("shrink-0", bordered || compact ? "size-3.5 text-muted-foreground" : "size-3")} aria-hidden />
        {compact ? <span className="tabular-nums">{value ? "+" : "1"}</span> : <span className="truncate">{value ? t("room") : t("alone")}</span>}
        <ChevronDown className={cn("shrink-0", bordered || compact ? "size-3 text-muted-foreground" : "size-3 opacity-60")} aria-hidden />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="w-64">
        <DropdownMenuRadioGroup value={value ? "room" : "alone"} onValueChange={(v) => onChange(v === "room")}>
          {(["alone", "room"] as const).map((v) => (
            <DropdownMenuRadioItem key={v} value={v} className="text-[13px]">
              <span className="flex flex-col">
                {t(`${v}Title`)}
                <span className="text-[11px] text-muted-foreground">{t(`${v}Hint`)}</span>
              </span>
            </DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/** While recording: save this meeting as Markdown once it's done (Settings › Transcripció). */
export function MarkdownSwitch({ value, onChange, className }: { value: boolean; onChange: (on: boolean) => void; className?: string }) {
  const { t } = useTranslation("start");
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <label className={cn(chip, "cursor-pointer gap-1.5", className)}>
          <FileText className="size-3 shrink-0" aria-hidden />
          <span className="truncate">{t("markdown")}</span>
          <Switch size="sm" checked={value} onCheckedChange={onChange} aria-label={t("markdownLabel")} />
        </label>
      </TooltipTrigger>
      <TooltipContent>{t("markdownHint")}</TooltipContent>
    </Tooltip>
  );
}
