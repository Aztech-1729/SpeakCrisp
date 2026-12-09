import { useEffect, useId, useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import { create } from "zustand";
import {
  commands,
  type RecognitionProvider,
  type RecognitionProviderStatus,
} from "@/bindings";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { Input } from "@/components/ui/Input";

const cloudModels = {
  mai_25: { name: "Microsoft MAI-Transcribe 2.5", key: "openrouter" },
  mai_2: { name: "Microsoft MAI-Transcribe 2", key: "openrouter" },
  scribe_v2: { name: "ElevenLabs Scribe v2", key: "openrouter" },
  gpt_4o: { name: "OpenAI GPT-4o Transcribe", key: "openrouter" },
  nova_3: { name: "Deepgram Nova-3", key: "openrouter" },
  gemini: { name: "Google Gemini 3.5 Transcribe", key: "google" },
  finch: { name: "Murf Finch Indic", key: "murf" },
  saaras_4: { name: "Sarvam Saaras v4", key: "sarvam" },
  open_router: { name: "OpenRouter", key: "openrouter" },
} as const;

const keyProviders = {
  openrouter: "OpenRouter",
  google: "Google AI Studio",
  murf: "Murf",
  sarvam: "Sarvam",
} as const;

const isCloudModel = (
  value: RecognitionProvider,
): value is keyof typeof cloudModels => value in cloudModels;

const useRecognitionProviderState = create<{
  active?: RecognitionProviderStatus;
  loadFailed: boolean;
}>(() => ({ loadFailed: false }));

let loading: Promise<void> | undefined;
export function useRecognitionProvider() {
  const state = useRecognitionProviderState();
  useEffect(() => {
    if (useRecognitionProviderState.getState().active || loading) return;
    loading = commands
      .getRecognitionProvider()
      .then((result) => {
        if (result.status === "ok") {
          useRecognitionProviderState.setState({
            active: result.data,
            loadFailed: false,
          });
        } else {
          useRecognitionProviderState.setState({ loadFailed: true });
        }
      })
      .catch(() => useRecognitionProviderState.setState({ loadFailed: true }))
      .finally(() => {
        loading = undefined;
      });
  }, []);
  return state;
}

export function RecognitionProviderSettings({
  onConfigured,
  compact = false,
}: {
  onConfigured?: () => Promise<void>;
  compact?: boolean;
}) {
  const { t } = useTranslation();
  const field = useId();
  const { active, loadFailed } = useRecognitionProvider();
  const [open, setOpen] = useState(false);
  const [provider, setProvider] = useState<RecognitionProvider>("offline");
  const [apiKey, setApiKey] = useState("");
  const [port, setPort] = useState("");
  const [model, setModel] = useState("");
  const [routerModel, setRouterModel] = useState("");
  const [saving, setSaving] = useState(false);
  const [failed, setFailed] = useState(false);

  const label = (value: RecognitionProvider) =>
    isCloudModel(value)
      ? cloudModels[value].name
      : t(`settings.models.dictationService.${value}`);

  const handleOpen = (next: boolean) => {
    setOpen(next);
    setApiKey("");
    if (next && active) {
      setProvider(active.provider);
      setPort(active.port?.toString() ?? "");
      setModel(active.model);
      setRouterModel(active.openrouter_model);
      setFailed(false);
    }
  };

  const keyGroup = isCloudModel(provider) ? cloudModels[provider].key : null;
  const hasKey = keyGroup && active?.configured_keys.includes(keyGroup);
  const localServer = provider === "local_server";
  const customRouter = provider === "open_router";

  const save = async (event: FormEvent) => {
    event.preventDefault();
    if (!active || saving || (onConfigured && provider === "offline")) return;
    setSaving(true);
    setFailed(false);
    try {
      const result = await commands.setRecognitionProvider(
        provider,
        apiKey.trim() || null,
        localServer ? Number(port) : null,
        localServer ? model.trim() : customRouter ? routerModel.trim() : null,
      );
      if (result.status === "error") {
        setFailed(true);
        return;
      }
      useRecognitionProviderState.setState({ active: result.data });
      await onConfigured?.();
      handleOpen(false);
    } catch {
      setFailed(true);
    } finally {
      setSaving(false);
    }
  };

  const title = t("settings.models.dictationService.title");
  return (
    <>
      <Button
        type="button"
        variant={compact ? "ghost" : "secondary"}
        size="sm"
        onClick={() => handleOpen(true)}
        aria-haspopup="dialog"
        title={title}
        className={compact ? "min-w-0 truncate" : undefined}
      >
        {active?.provider && active.provider !== "offline"
          ? label(active.provider)
          : title}
      </Button>
      <Dialog
        open={open}
        onOpenChange={handleOpen}
        title={title}
        description={t("settings.models.dictationService.description")}
        closeLabel={t("common.close")}
        dismissible={!saving}
        className="rounded-2xl"
        contentFades={false}
        footer={
          <Button
            type="submit"
            form={field}
            disabled={
              !active || saving || (!!onConfigured && provider === "offline")
            }
          >
            {t("settings.models.dictationService.use")}
          </Button>
        }
      >
        <form
          id={field}
          onSubmit={save}
          className="flex flex-col gap-3 text-sm"
        >
          <label className="flex flex-col gap-1.5 font-medium">
            {title}
            <select
              className="rounded-md border border-line-strong bg-background px-3 py-2 text-text focus-visible:border-logo-primary focus-visible:outline-none"
              value={provider}
              disabled={!active || saving}
              onChange={(event) => {
                setProvider(event.target.value as RecognitionProvider);
                setApiKey("");
                setFailed(false);
              }}
            >
              <option value="offline" disabled={!!onConfigured}>
                {label("offline")}
              </option>
              <option value="local_server">{label("local_server")}</option>
              <optgroup label={t("settings.models.dictationService.cloud")}>
                {Object.keys(cloudModels).map((value) => (
                  <option key={value} value={value}>
                    {label(value as RecognitionProvider)}
                  </option>
                ))}
              </optgroup>
            </select>
          </label>
          {keyGroup && (
            <>
              <p className="text-ink-2">
                {t("settings.models.dictationService.cloudInfo")}
              </p>
              {provider === "saaras_4" && (
                <p className="text-ink-2">
                  {t("settings.models.dictationService.saarasLimit")}
                </p>
              )}
              <label className="flex flex-col gap-1.5 font-medium">
                <span>
                  {t("settings.models.dictationService.apiKey")}{" "}
                  <span className="text-ink-3">({keyProviders[keyGroup]})</span>
                </span>
                <Input
                  type="password"
                  value={apiKey}
                  onChange={(event) => setApiKey(event.target.value)}
                  placeholder={
                    hasKey
                      ? t("settings.models.dictationService.keySaved")
                      : undefined
                  }
                  required={!hasKey}
                  autoComplete="off"
                  spellCheck={false}
                  disabled={saving}
                />
              </label>
            </>
          )}
          {localServer && (
            <>
              <p className="text-ink-2">
                {t("settings.models.dictationService.localInfo")}
              </p>
              <label className="flex flex-col gap-1.5 font-medium">
                {t("settings.models.dictationService.port")}
                <Input
                  type="number"
                  min={1}
                  max={65535}
                  required
                  value={port}
                  onChange={(event) => setPort(event.target.value)}
                  disabled={saving}
                />
              </label>
            </>
          )}
          {(localServer || customRouter) && (
            <label className="flex flex-col gap-1.5 font-medium">
              {t("settings.models.dictationService.model")}
              <Input
                required
                maxLength={256}
                value={customRouter ? routerModel : model}
                onChange={(event) =>
                  (customRouter ? setRouterModel : setModel)(event.target.value)
                }
                disabled={saving}
              />
            </label>
          )}
          {failed || loadFailed ? (
            <p role="alert" className="text-error">
              {t("settings.models.dictationService.error")}
            </p>
          ) : !active ? (
            <p role="status">{t("common.loading")}</p>
          ) : null}
        </form>
      </Dialog>
    </>
  );
}
