import { version as packageVersion } from "../../../../package.json";
import banner from "../../../../assets/speakcrisp-banner.webp";
import React, { useState, useEffect } from "react";
import { useTranslation } from "react-i18next";
import { getVersion } from "@tauri-apps/api/app";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { SettingContainer } from "../../ui/SettingContainer";
import { AppDataDirectory } from "../AppDataDirectory";
import { AppLanguageSelector } from "../AppLanguageSelector";
import { ShowWhatsNewOnUpdate } from "../ShowWhatsNewOnUpdate";
import { ThemeSelector } from "../ThemeSelector";
import { LogDirectory } from "../debug";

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
    <div className="max-w-3xl w-full mx-auto space-y-6">
      <header className="relative isolate flex min-h-40 items-center overflow-hidden rounded-panel bg-slate-950 px-6 py-8 sm:min-h-52 sm:px-8">
        <img
          src={banner}
          alt=""
          className="absolute inset-0 -z-10 h-full w-full object-cover object-right"
        />
        <div className="absolute inset-0 -z-10 bg-linear-to-r from-slate-950 via-slate-950/70 to-transparent" />
        <div>
          <h1 className="text-2xl font-semibold tracking-tight text-white sm:text-3xl">
            {t("appName")}
          </h1>
          {/* eslint-disable-next-line i18next/no-literal-string */}
          <p className="mt-2 font-mono text-sm text-teal-200">v{version}</p>
        </div>
      </header>
      <SettingsGroup title={t("settings.about.title")}>
        <AppLanguageSelector descriptionMode="tooltip" grouped={true} />
        <ThemeSelector descriptionMode="tooltip" grouped={true} />
        <ShowWhatsNewOnUpdate descriptionMode="tooltip" grouped={true} />

        <AppDataDirectory descriptionMode="tooltip" grouped={true} />
        <LogDirectory grouped={true} />
      </SettingsGroup>

      <SettingsGroup title={t("settings.about.acknowledgments.title")}>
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
