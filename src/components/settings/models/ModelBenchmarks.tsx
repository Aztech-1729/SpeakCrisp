import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { GradeChip } from "@/components/shared/GradeChip";
import { languageName } from "@/lib/constants/languages";
import { gradeForError } from "@/lib/models/catalog";
import {
  benchmarkModels,
  benchmarkResults,
  errorPercent,
  type BenchmarkModel,
} from "@/lib/models/benchmarks";

const SELECT_CLASS =
  "min-w-0 rounded-md border border-line-strong bg-background px-2.5 py-2 text-sm text-text focus-visible:border-logo-primary focus-visible:outline-none";

const devices = [
  { index: 0, name: "Vulkan · NVIDIA RTX 3050 A" },
  { index: 2, name: "CPU · Intel Core i5-12450H" },
] as const;
const modelKeys = (Object.keys(benchmarkModels) as BenchmarkModel[]).filter(
  (key) => benchmarkResults[key]?.length,
);

function Meter({
  words,
  errors,
  label,
  locale,
  graded = true,
}: {
  words: number;
  errors: number;
  label: string;
  locale: string;
  graded?: boolean;
}) {
  const ratio = errorPercent(words, errors);
  const grade = gradeForError(ratio);
  const percent = new Intl.NumberFormat(locale, {
    style: "percent",
    maximumFractionDigits: 2,
  });
  return (
    <div className="flex flex-wrap items-center justify-between gap-x-2 gap-y-1">
      <dt>{label}</dt>
      <dd className="inline-flex items-center gap-2 tabular-nums">
        <span>{percent.format(ratio / 100)}</span>
        {graded && <GradeChip letter={grade.letter} label={grade.label} />}
      </dd>
    </div>
  );
}

export function ModelBenchmarks() {
  const { t, i18n } = useTranslation();
  const [open, setOpen] = useState(false);
  const [model, setModel] = useState<BenchmarkModel>("parakeet");
  const [device, setDevice] = useState(0);
  const results = benchmarkResults[model]?.filter(
    (row) => row.device === device,
  );
  const batch = results?.filter((row) => row.mode === "batch");
  const live = results?.filter((row) => row.mode === "live");
  const nameOf = (language: string) =>
    language === "mixed"
      ? t("benchmarks.mixed")
      : languageName(language, i18n.language);
  const timing = new Intl.NumberFormat(i18n.language, {
    style: "unit",
    unit: "second",
    maximumFractionDigits: 2,
  });
  const seconds = (milliseconds: number | null | undefined) =>
    milliseconds == null ? "—" : timing.format(milliseconds / 1000);
  const measuredTiming = (
    milliseconds: number | null | undefined,
    completed: number | undefined,
    clips: number,
  ) =>
    completed !== undefined && completed < clips
      ? `${seconds(milliseconds)} · ${completed}/${clips}`
      : seconds(milliseconds);
  const decimal = new Intl.NumberFormat(i18n.language, {
    maximumFractionDigits: 1,
  });

  if (!modelKeys.length) return null;

  return (
    <>
      <Button
        size="sm"
        variant="secondary"
        aria-haspopup="dialog"
        onClick={() => setOpen(true)}
      >
        {t("benchmarks.title")}
      </Button>
      <Dialog
        open={open}
        onOpenChange={setOpen}
        title={t("benchmarks.title")}
        description={t("benchmarks.description")}
        closeLabel={t("common.close")}
        className="rounded-2xl sm:max-w-2xl"
        contentFades={false}
      >
        <div className="grid gap-3 sm:grid-cols-[minmax(0,1fr)_minmax(0,0.8fr)]">
          <label className="flex min-w-0 flex-col gap-1.5 text-sm font-medium">
            {t("benchmarks.model")}
            <select
              value={model}
              onChange={(event) =>
                setModel(event.currentTarget.value as BenchmarkModel)
              }
              className={SELECT_CLASS}
            >
              {modelKeys.map((key) => (
                <option key={key} value={key}>
                  {benchmarkModels[key].name}
                </option>
              ))}
            </select>
          </label>
          <label className="flex min-w-0 flex-col gap-1.5 text-sm font-medium">
            {t("benchmarks.device")}
            <select
              value={device}
              onChange={(event) => setDevice(Number(event.currentTarget.value))}
              className={SELECT_CLASS}
            >
              {devices.map(({ index, name }) => (
                <option key={index} value={index}>
                  {name}
                </option>
              ))}
            </select>
          </label>
        </div>

        <div className="mt-4 grid gap-4 text-sm">
          {model === "pair" && device === 0 && (
            <p className="text-xs text-ink-3">{t("benchmarks.hybrid")}</p>
          )}
          <section className="grid gap-2">
            <h3 className="font-semibold">{t("benchmarks.batch")}</h3>
            <div className="grid gap-2 min-[530px]:grid-cols-2">
              {batch?.map((row) => (
                <div
                  key={`${row.language}-${row.condition}-${row.backend}`}
                  className="rounded-xl border border-line bg-wash p-3"
                >
                  <p className="font-semibold">
                    {nameOf(row.language)}
                    {row.language !== "mixed" && (
                      <> · {t(`benchmarks.${row.condition}`)}</>
                    )}
                  </p>
                  <p className="mt-1 text-xs text-ink-3">
                    {row.clips === 1
                      ? timing.format(row.seconds)
                      : t("benchmarks.sample", {
                          clips: decimal.format(row.clips),
                          duration: timing.format(row.seconds),
                        })}
                  </p>
                  <dl className="mt-2 grid gap-1 text-xs">
                    <Meter
                      words={row.words}
                      errors={row.errors}
                      label={t("benchmarks.wer")}
                      locale={i18n.language}
                    />
                    <div className="flex justify-between gap-2">
                      <dt>{t("benchmarks.first")}</dt>
                      <dd className="tabular-nums">
                        {measuredTiming(
                          row.firstMs,
                          row.finalizedClips,
                          row.clips,
                        )}
                      </dd>
                    </div>
                    <div className="flex justify-between gap-2">
                      <dt>{t("benchmarks.warm")}</dt>
                      <dd className="tabular-nums">
                        {seconds(row.warmMs)}
                        {row.speed != null &&
                          ` · ${decimal.format(row.speed)}×`}
                      </dd>
                    </div>
                  </dl>
                </div>
              ))}
            </div>
          </section>

          <section className="grid gap-2">
            <h3 className="font-semibold">{t("benchmarks.live")}</h3>
            {live?.length ? (
              <>
                <p className="text-xs text-ink-3">{t("benchmarks.liveNote")}</p>
                <div className="grid gap-2 min-[530px]:grid-cols-2">
                  {live.map((row) => (
                    <div
                      key={`${row.language}-${row.condition}-${row.backend}`}
                      className="rounded-xl border border-line bg-wash p-3"
                    >
                      <p className="font-semibold">
                        {nameOf(row.language)} ·{" "}
                        {t(`benchmarks.${row.condition}`)}
                      </p>
                      <p className="mt-1 text-xs text-ink-3">
                        {t("benchmarks.sample", {
                          clips: decimal.format(row.clips),
                          duration: timing.format(row.seconds),
                        })}
                      </p>
                      <dl className="mt-2 grid gap-1 text-xs">
                        <Meter
                          words={row.words}
                          errors={row.errors}
                          label={t("benchmarks.wer")}
                          locale={i18n.language}
                        />
                        <Meter
                          words={row.words}
                          errors={row.previewErrors ?? row.words}
                          label={t("benchmarks.previewWer")}
                          locale={i18n.language}
                          graded={false}
                        />
                        <div className="flex justify-between gap-2">
                          <dt>{t("benchmarks.firstPreview")}</dt>
                          <dd className="tabular-nums">
                            {measuredTiming(
                              row.firstPreviewMs,
                              row.previewClips,
                              row.clips,
                            )}
                          </dd>
                        </div>
                        <div className="flex justify-between gap-2">
                          <dt>{t("benchmarks.afterStop")}</dt>
                          <dd className="tabular-nums">
                            {measuredTiming(
                              row.afterStopMs,
                              row.finalizedClips,
                              row.clips,
                            )}
                          </dd>
                        </div>
                      </dl>
                    </div>
                  ))}
                </div>
              </>
            ) : (
              <p className="text-xs text-ink-3">
                {t(
                  model === "nemotron"
                    ? "benchmarks.liveUnmeasured"
                    : "benchmarks.liveUnavailable",
                )}
              </p>
            )}
          </section>
        </div>
      </Dialog>
    </>
  );
}
