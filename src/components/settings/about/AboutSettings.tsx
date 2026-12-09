import { version as packageVersion } from "../../../../package.json";
import { Layers, Settings2 } from "lucide-react";
import React, { useState, useEffect } from "react";
import { useTranslation } from "react-i18next";
import { getVersion } from "@tauri-apps/api/app";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { SettingContainer } from "../../ui/SettingContainer";
import { AppDataDirectory } from "../AppDataDirectory";
import { AppLanguageSelector } from "../AppLanguageSelector";
import { ShowWhatsNewOnUpdate } from "../ShowWhatsNewOnUpdate";
import { ThemeSelector } from "../ThemeSelector";
import { UpdateChecksToggle } from "../UpdateChecksToggle";
import { LogDirectory } from "../debug";
import { SpeakCrispMark } from "../../icons/SpeakCrispWordmark";

export const AboutSettings: React.FC = () => {
  const { t } = useTranslation();
  const [version, setVersion] = useState(packageVersion);

  useEffect(() => {
    const fetchVersion = async () => {
      try {
        const appVersion = await getVersion();
        setVersion(appVersion);
      } catch (error) {
        console.error("Failed to get app version:", error);
      }
    };

    fetchVersion();
  }, []);

  return (
    <div className="max-w-4xl w-full mx-auto space-y-4">
      <h1 className="glass-page-title">{t("sidebar.about")}</h1>
      <header className="glass-surface flex min-h-32 items-center gap-5 p-5 sm:p-6">
        <span className="glass-about-mark" aria-hidden="true">
          <SpeakCrispMark large />
        </span>
        <div>
          <h2 className="text-2xl font-semibold tracking-tight sm:text-3xl">
            {t("appName")}
          </h2>
          {/* eslint-disable-next-line i18next/no-literal-string */}
          <p className="glass-section-action mt-2 font-mono text-sm">
            v{version}
          </p>
        </div>
      </header>
      <SettingsGroup title={t("settings.about.title")} icon={<Settings2 />}>
        <AppLanguageSelector descriptionMode="tooltip" grouped={true} />
        <ThemeSelector descriptionMode="tooltip" grouped={true} />
        <UpdateChecksToggle descriptionMode="tooltip" grouped={true} />
        <ShowWhatsNewOnUpdate descriptionMode="tooltip" grouped={true} />

        <AppDataDirectory descriptionMode="tooltip" grouped={true} />
        <LogDirectory grouped={true} />
      </SettingsGroup>

      <SettingsGroup
        title={t("settings.about.acknowledgments.title")}
        icon={<Layers />}
      >
        <SettingContainer
          title={t("settings.about.acknowledgments.ggml.title")}
          description={t("settings.about.acknowledgments.ggml.description")}
          grouped={true}
          layout="stacked"
        >
          <div className="text-sm text-ink-3">
            {t("settings.about.acknowledgments.ggml.details")}
          </div>
        </SettingContainer>
      </SettingsGroup>
    </div>
  );
};
