import { version } from "../../../package.json";
import React from "react";

import UpdateChecker from "../update-checker";
import ModelSelector from "../model-selector";
import NoticeChip from "./NoticeChip";
import TranscriptionStatus from "./TranscriptionStatus";
import {
  RecognitionProviderSettings,
  useRecognitionProvider,
} from "../settings/models/RecognitionProviderSettings";

interface FooterProps {
  onShowHistory: () => void;
}

const Footer: React.FC<FooterProps> = ({ onShowHistory }) => {
  const { active } = useRecognitionProvider();
  return (
    <footer className="glass-footer w-full shrink-0">
      <div className="flex min-w-0 justify-between items-center gap-2 text-xs px-4 py-2.5 text-ink-2">
        <div className="flex min-w-0 items-center gap-3">
          {active && active.provider !== "offline" ? (
            <RecognitionProviderSettings compact />
          ) : (
            <ModelSelector />
          )}
          <TranscriptionStatus onShowHistory={onShowHistory} />
        </div>

        <div className="flex shrink-0 items-center gap-3">
          <div className="flex items-center gap-1">
            {/* eslint-disable-next-line i18next/no-literal-string */}
            <span>v{version}</span>
          </div>
          <UpdateChecker className="glass-section-action" />
          <NoticeChip />
        </div>
      </div>
    </footer>
  );
};

export default Footer;
