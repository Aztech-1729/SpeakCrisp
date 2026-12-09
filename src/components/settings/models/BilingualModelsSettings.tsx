import { useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import { commands, type BilingualModels } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { useSettings } from "@/hooks/useSettings";
import { languageName } from "@/lib/constants/languages";
import { useModelStore } from "@/stores/modelStore";

const languages = { english: "en", hindi: "hi" } as const;

export function BilingualModelsSettings() {
  const { t, i18n } = useTranslation();
  const { getSetting, refreshSettings } = useSettings();
  const models = useModelStore((state) => state.models);
  const current = useModelStore((state) => state.currentModel);
  const saved = getSetting("bilingual_models");
  const [open, setOpen] = useState(false);
  const [pair, setPair] = useState<BilingualModels>({
    english: "",
    hindi: "",
    mixed: null,
  });
  const [saving, setSaving] = useState(false);
  const [failed, setFailed] = useState(false);
  const available = (language: string) =>
    models.filter(
      (m) => m.is_downloaded && m.supported_languages.includes(language),
    );
  const display = (model: string) =>
    models.find((entry) => entry.id === model)?.name;
  const openSettings = () => {
    const hindi =
      saved?.hindi ||
      (available("hi").some((m) => m.id === current)
        ? current
        : available("hi")[0]?.id) ||
      "";
    const english =
      saved?.english || available("en").find((m) => m.id !== hindi)?.id || "";
    setPair({ english, hindi, mixed: saved?.mixed ?? null });
    setFailed(false);
    setOpen(true);
  };

  const save = async (selection: BilingualModels | null) => {
    setSaving(true);
    setFailed(false);
    try {
      const result = await commands.setBilingualModels(selection);
      if (result.status === "error") {
        setFailed(true);
        return;
      }
      await Promise.all([
        refreshSettings(),
        useModelStore.getState().loadCurrentModel(),
      ]);
      setOpen(false);
    } catch {
      setFailed(true);
    } finally {
      setSaving(false);
    }
  };

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (pair.english && pair.hindi && pair.english !== pair.hindi)
      void save(pair);
  };
  const title = t("settings.models.bilingual.title");

  return (
    <>
      <Button
        type="button"
        variant={saved?.hindi === current ? "primary-soft" : "secondary"}
        size="sm"
        aria-haspopup="dialog"
        onClick={openSettings}
      >
        {title}
      </Button>
      <Dialog
        open={open}
        onOpenChange={setOpen}
        title={title}
        description={t("settings.models.bilingual.description")}
        closeLabel={t("common.close")}
        dismissible={!saving}
        className="rounded-2xl"
        contentFades={false}
      >
        <form onSubmit={submit} className="flex flex-col gap-3 text-sm">
          {(Object.keys(languages) as Array<keyof typeof languages>).map(
            (key) => (
              <label key={key} className="flex flex-col gap-1.5 font-medium">
                {languageName(languages[key], i18n.language)}
                <select
                  required
                  disabled={saving}
                  value={pair[key]}
                  onChange={(event) => {
                    const model = event.target.value;
                    setPair({
                      ...pair,
                      [key]: model,
                      mixed: model === pair.mixed ? null : pair.mixed,
                    });
                  }}
                  className="rounded-md border border-line-strong bg-background px-3 py-2 text-text focus-visible:border-logo-primary focus-visible:outline-none"
                >
                  <option value="">
                    {t("settings.models.bilingual.selectModel")}
                  </option>
                  {available(languages[key]).map((model) => (
                    <option key={model.id} value={model.id}>
                      {display(model.id)}
                    </option>
                  ))}
                </select>
              </label>
            ),
          )}
          <label className="flex flex-col gap-1.5 font-medium">
            {t("settings.models.bilingual.mixedModel")}
            <select
              disabled={saving}
              value={pair.mixed ?? ""}
              onChange={(event) =>
                setPair({ ...pair, mixed: event.target.value || null })
              }
              className="rounded-md border border-line-strong bg-background px-3 py-2 text-text focus-visible:border-logo-primary focus-visible:outline-none"
            >
              <option value="">{t("settings.models.bilingual.usePair")}</option>
              {available("hi")
                .filter(
                  (model) =>
                    model.id !== pair.english &&
                    model.id !== pair.hindi &&
                    model.supported_languages.includes("en"),
                )
                .map((model) => (
                  <option key={model.id} value={model.id}>
                    {model.name}
                  </option>
                ))}
            </select>
            <span className="text-xs font-normal text-ink-3">
              {t("settings.models.bilingual.mixedInfo")}
            </span>
          </label>
          {failed && (
            <p role="alert" className="text-error">
              {t("settings.models.bilingual.saveError")}
            </p>
          )}
          <div className="mt-2 flex flex-wrap justify-end gap-2">
            {saved && (
              <Button
                type="button"
                variant="ghost"
                disabled={saving}
                onClick={() => void save(null)}
              >
                {t("settings.models.bilingual.useOne")}
              </Button>
            )}
            <Button
              type="submit"
              disabled={
                saving ||
                !pair.english ||
                !pair.hindi ||
                pair.english === pair.hindi
              }
            >
              {t(
                pair.mixed
                  ? "settings.models.bilingual.applyModels"
                  : "settings.models.bilingual.usePair",
              )}
            </Button>
          </div>
        </form>
      </Dialog>
    </>
  );
}
