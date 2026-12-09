import { useTranslation } from "react-i18next";
import type { AutomaticTranslation as Target } from "@/bindings";
import { Dropdown } from "@/components/ui/Dropdown";
import { SettingContainer } from "@/components/ui/SettingContainer";
import { useSettings } from "@/hooks/useSettings";
import { languageName } from "@/lib/constants/languages";

export function AutomaticTranslation({
  grouped = true,
}: {
  grouped?: boolean;
}) {
  const { t, i18n } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const target = getSetting("automatic_translation") ?? "off";
  const provider = getSetting("post_process_provider_id");
  const model = provider && getSetting("post_process_models")?.[provider];
  const title = t("settings.models.bilingual.translation");

  return (
    <>
      <SettingContainer
        title={title}
        description={t("settings.models.bilingual.translationInfo")}
        grouped={grouped}
      >
        <Dropdown
          className="min-w-[140px]"
          selectedValue={target}
          disabled={isUpdating("automatic_translation")}
          options={[
            {
              value: "off",
              label: t("settings.models.bilingual.keepLanguage"),
            },
            { value: "english", label: languageName("en", i18n.language) },
            { value: "hindi", label: languageName("hi", i18n.language) },
          ]}
          onSelect={(value) =>
            void updateSetting("automatic_translation", value as Target)
          }
        />
      </SettingContainer>
      {target !== "off" && !model && (
        <p className="px-4 pb-2 text-sm text-ink-2">
          {t("settings.models.bilingual.translationSetup")}
        </p>
      )}
    </>
  );
}
