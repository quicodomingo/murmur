import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { ask } from "@tauri-apps/plugin-dialog";
import { Package } from "lucide-react";

import * as backend from "@/lib/backend";
import { bytes, deleteModel, downloadModel, useModels } from "@/lib/models";
import { MODEL_GROUPS, modelUsage, type Usage } from "@/lib/modelUsage";
import type { Settings } from "@/lib/settings";
import type { MeetingSummary, ModelId } from "@/lib/types";
import { inSentence, locale } from "@/lib/i18n";
import { cn } from "@/lib/utils";

/** Each group's colour in the storage bar (DESIGN.md › Configuració › Models). */
const GROUP_COLOUR = { live: "bg-mm-speaker-1", final: "bg-mm-speaker-3", punctuation: "bg-mm-speaker-4", summary: "bg-mm-speaker-2" } as const;

const button = "h-6 shrink-0 rounded-md border border-input bg-background px-2.5 text-[12px] hover:bg-muted disabled:opacity-50";

/** The usage of every model, from the settings and the meetings of the last 30 days. */
export function useModelUsage(settings: Settings, meetings: MeetingSummary[]) {
  const models = useModels();
  return useMemo(
    () => modelUsage({ settings, meetings, installed: (id) => !!models.status[id]?.installed }),
    [settings, meetings, models.status],
  );
}

/**
 * Configuració › Models (docs/mockups/models.html): the only place where models are downloaded
 * and deleted. How much they take on this computer, which ones the settings (or a recent meeting)
 * use, and "Allibera" for the rest at once.
 */
export function ModelsSettings({ settings, meetings }: { settings: Settings; meetings: MeetingSummary[] }) {
  const { t } = useTranslation("settings");
  const models = useModels();
  const usage = useModelUsage(settings, meetings);
  const installed = (id: ModelId) => !!models.status[id]?.installed;
  const size = (id: ModelId) => models.status[id]?.bytes ?? 0;
  const all = MODEL_GROUPS.flatMap((g) => g.models.map((id) => ({ id, group: g.id })));
  const total = all.filter(({ id }) => installed(id)).reduce((n, { id }) => n + size(id), 0);
  const idle = all.filter(({ id }) => installed(id) && usage[id].state === "idle" && !models.downloading[id]);
  const idleBytes = idle.reduce((n, { id }) => n + size(id), 0);

  const free = async () => {
    const list = idle.map(({ id }) => `· ${t(`modelsTab.names.${id}`)} (${bytes(size(id))})`).join("\n");
    const message = `${t("modelsTab.freeMessage")}\n\n${list}`;
    const ok = backend.isTauri()
      ? await ask(message, { title: t("modelsTab.freeTitle", { size: bytes(idleBytes) }), kind: "warning", okLabel: t("modelsTab.freeConfirm"), cancelLabel: t("common:cancel") })
      : window.confirm(message);
    if (!ok) return;
    for (const { id } of idle) await deleteModel(id);
  };

  return (
    <>
      <p className="mb-4 px-1 text-[12px] leading-snug text-muted-foreground">{t("modelsTab.intro")}</p>
      <section className="mb-5 rounded-[10px] border border-border bg-background px-3.5 pt-3.5 pb-3">
        <div className="flex items-baseline gap-2">
          <span className="text-[22px] font-bold tracking-[-0.01em] tabular-nums">{bytes(total)}</span>
          <span className="text-[12px] text-muted-foreground">{t("modelsTab.total")}</span>
          {idle.length > 0 && (
            <button type="button" className={cn(button, "ml-auto self-center")} onClick={() => void free()}>
              {t("modelsTab.free", { size: bytes(idleBytes) })}
            </button>
          )}
        </div>
        {total > 0 && (
          <div className="mt-2.5 mb-2 flex h-2 gap-0.5 overflow-hidden rounded-full bg-mm-meter-off" aria-hidden>
            {all
              .filter(({ id }) => installed(id))
              .map(({ id, group }) => (
                <i
                  key={id}
                  className={cn("block h-full transition-[flex-basis] duration-300", usage[id].state === "idle" ? "bg-mm-text-tertiary" : GROUP_COLOUR[group])}
                  style={{ flexBasis: `${(size(id) / total) * 100}%` }}
                />
              ))}
          </div>
        )}
        <div className="flex flex-wrap gap-x-3.5 gap-y-1 text-[11px] text-muted-foreground">
          {MODEL_GROUPS.filter((g) => g.models.some((id) => installed(id) && usage[id].state !== "idle")).map((g) => (
            <span key={g.id} className="inline-flex items-center gap-1.5">
              <i className={cn("inline-block size-2 rounded-[2px]", GROUP_COLOUR[g.id])} />
              {t(`modelsTab.groups.${g.id}`)}
            </span>
          ))}
          {idle.length > 0 && (
            <span className="inline-flex items-center gap-1.5">
              <i className="inline-block size-2 rounded-[2px] bg-mm-text-tertiary" />
              {t("modelsTab.idleLegend", { size: bytes(idleBytes) })}
            </span>
          )}
        </div>
      </section>

      {MODEL_GROUPS.map((g) => (
        <section key={g.id} className="mb-5">
          <h3 className="mb-1.5 flex px-1 text-[12px] font-semibold text-muted-foreground">
            {t(`modelsTab.groups.${g.id}`)}
            <span className="ml-auto font-normal">{t(`modelsTab.groupHints.${g.id}`)}</span>
          </h3>
          <div className="divide-y divide-border rounded-[10px] border border-border bg-background">
            {g.models.map((id) => (
              <ModelLine key={id} id={id} usage={usage[id]} />
            ))}
          </div>
        </section>
      ))}
    </>
  );
}

function ModelLine({ id, usage }: { id: ModelId; usage: Usage }) {
  const { t } = useTranslation("settings");
  const { status: all, downloading: active } = useModels();
  const status = all[id];
  const downloading = active[id];
  if (!status) return null;
  const idle = status.installed && usage.state === "idle";
  const why =
    usage.state === "idle"
      ? t(`modelsTab.why.${usage.why}`, {
          language: usage.params?.language ? inSentence(t(`transcription.languages.${usage.params.language === "ca-es" ? "caEs" : usage.params.language}`)) : "",
          provider: usage.params?.provider ? t(`intelligence.providers.${usage.params.provider}`) : "",
        })
      : null;

  const remove = async () => {
    const name = t(`modelsTab.names.${id}`);
    const message = t("model.deleteMessage", { name, size: bytes(status.bytes) });
    const ok = backend.isTauri()
      ? await ask(message, { title: t("model.deleteTitle"), kind: "warning", okLabel: t("model.deleteConfirm"), cancelLabel: t("common:cancel") })
      : window.confirm(message);
    if (ok) await deleteModel(id);
  };

  let action: React.ReactNode;
  if (downloading) {
    action = (
      <button type="button" className={button} onClick={() => backend.cancelModelDownload(id)}>
        {t("model.stop")}
      </button>
    );
  } else if (usage.state === "needed" && status.installed) {
    action = <span className="shrink-0 rounded-[4px] bg-mm-fill-subtle px-1.5 py-px text-[10px] font-semibold text-muted-foreground">{t("modelsTab.needed")}</span>;
  } else if (status.installed) {
    action = (
      <button type="button" className={cn(button, "text-destructive")} onClick={() => void remove()}>
        {t("modelsTab.delete")}
      </button>
    );
  } else if (status.downloadable) {
    action = (
      <button type="button" className={button} onClick={() => downloadModel(id)}>
        {status.downloaded ? t("model.resume") : t("model.download")}
      </button>
    );
  } else {
    action = null;
  }
  const share = downloading?.total ? downloading.done / downloading.total : 0;

  return (
    <div className="flex items-center gap-3 px-3 py-2.5">
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-1.5">
          <span className={cn("text-[13px]", idle ? "text-muted-foreground" : "font-medium")}>{t(`modelsTab.names.${id}`)}</span>
          {status.installed && usage.state !== "idle" && (
            <span className="rounded-[4px] bg-mm-fill-subtle px-1.5 py-px text-[10px] font-semibold">{t("modelsTab.inUse")}</span>
          )}
          {idle && <span className="rounded-[4px] px-1.5 py-px text-[10px] font-semibold text-muted-foreground shadow-[inset_0_0_0_1px_var(--mm-separator)]">{t("modelsTab.idle")}</span>}
        </div>
        <div className="mt-0.5 text-[11px] leading-snug text-muted-foreground">
          {t(`modelsTab.sources.${id}`)}
          {" · "}
          {idle && why ? why : t(`modelsTab.purposes.${id}`)}
        </div>
        {downloading && (
          <>
            <div className="mt-1.5 h-1 w-56 overflow-hidden rounded-full bg-mm-meter-off" role="progressbar" aria-label={t("model.progress", { name: t(`modelsTab.names.${id}`) })} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.floor(share * 100)}>
              <div className="h-full rounded-full bg-mm-toggle-on transition-[width] duration-300" style={{ width: `${share * 100}%` }} />
            </div>
            <div className="mt-1 text-[11px] tabular-nums text-muted-foreground">{t("modelsTab.downloading", { done: bytes(downloading.done), total: bytes(downloading.total || status.bytes) })}</div>
          </>
        )}
      </div>
      <span className="w-16 shrink-0 text-right text-[12px] tabular-nums text-muted-foreground">{bytes(status.bytes)}</span>
      {action}
    </div>
  );
}

/**
 * Where a feature's models used to be listed in full (Transcripció, Intel·ligència): one line
 * saying which ones it uses and whether they're here, leading to Models. If one is missing, it
 * can be downloaded from here.
 */
export function ModelsLine({ ids, onGoTo }: { ids: ModelId[]; onGoTo: () => void }) {
  const { t } = useTranslation("settings");
  const { status, downloading } = useModels();
  const known = ids.filter((id) => status[id]);
  if (!known.length) return null;
  const names = new Intl.ListFormat(locale(), { type: "conjunction" }).format(known.map((id) => t(`modelsTab.short.${id}`)));
  const missing = known.filter((id) => !status[id]!.installed && !downloading[id]);
  const downloadable = missing.filter((id) => status[id]!.downloadable);
  const busy = known.filter((id) => downloading[id]);
  const size = bytes(known.reduce((n, id) => n + (status[id]?.bytes ?? 0), 0));
  return (
    <div className="flex items-center gap-2 bg-mm-fill-subtle px-3 py-2 text-[11px] text-muted-foreground">
      <Package className="size-3.5 shrink-0" aria-hidden />
      <span className="min-w-0 flex-1">
        {busy.length
          ? t("modelsTab.lineDownloading", { names })
          : missing.length
            ? t("modelsTab.lineMissing", { names: new Intl.ListFormat(locale(), { type: "conjunction" }).format(missing.map((id) => t(`modelsTab.short.${id}`))), size: bytes(missing.reduce((n, id) => n + (status[id]?.bytes ?? 0), 0)) })
            : t("modelsTab.lineUses", { names, size, count: known.length })}
      </span>
      {downloadable.length > 0 && !busy.length && (
        <button type="button" className="shrink-0 text-mm-link hover:underline" onClick={() => downloadable.forEach((id) => downloadModel(id))}>
          {t("model.download")}
        </button>
      )}
      <button type="button" className="shrink-0 text-mm-link hover:underline" onClick={onGoTo}>
        {t("modelsTab.goTo")}
      </button>
    </div>
  );
}
