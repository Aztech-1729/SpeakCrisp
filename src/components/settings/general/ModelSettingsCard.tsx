import React from "react";
import { useTranslation } from "react-i18next";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { LanguageSelector } from "../LanguageSelector";
import { TranslateToEnglish } from "../TranslateToEnglish";
import { AutomaticTranslation } from "../AutomaticTranslation";
import { ToggleSwitch } from "../../ui/ToggleSwitch";
import { useModelStore } from "../../../stores/modelStore";
import { useSettings } from "@/hooks/useSettings";
import type { ModelInfo } from "@/bindings";

export const ModelSettingsCard: React.FC = () => {
  const { t } = useTranslation();
  const { currentModel, models } = useModelStore();
  const { getSetting, updateSetting, isUpdating } = useSettings();

  const currentModelInfo = models.find((m: ModelInfo) => m.id === currentModel);

  const showLanguageSelector =
    currentModelInfo?.supports_language_selection ?? false;
  const supportsTranslation = currentModelInfo?.supports_translation ?? false;
  const automatic = getSetting("automatic_translation") ?? "off";
  const romanHindi = (grouped: boolean) => (
    <ToggleSwitch
      grouped={grouped}
      label={t("settings.models.bilingual.romanHindiTitle")}
      description={t("settings.models.bilingual.romanHindiInfo")}
      checked={getSetting("romanize_hindi") ?? false}
      isUpdating={isUpdating("romanize_hindi")}
      onChange={(enabled) => void updateSetting("romanize_hindi", enabled)}
    />
  );
  if (!currentModel || !currentModelInfo) {
    return (
      <>
        {romanHindi(false)}
        <AutomaticTranslation grouped={false} />
      </>
    );
  }

  return (
    <SettingsGroup
      title={t("settings.modelSettings.title", {
        model: currentModelInfo.name,
      })}
    >
      {showLanguageSelector && (
        <LanguageSelector
          descriptionMode="tooltip"
          grouped={true}
          modelId={currentModelInfo.id}
          supportedLanguages={currentModelInfo.supported_languages}
        />
      )}
      {romanHindi(true)}
      <AutomaticTranslation />
      {supportsTranslation && automatic === "off" && (
        <TranslateToEnglish descriptionMode="tooltip" grouped={true} />
      )}
    </SettingsGroup>
  );
};
