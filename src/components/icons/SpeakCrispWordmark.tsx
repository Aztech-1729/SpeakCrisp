import { AudioLines, Mic } from "lucide-react";
import { useTranslation } from "react-i18next";

export function SpeakCrispMark({ large = false }: { large?: boolean }) {
  return (
    <span
      className="glass-section-action inline-flex shrink-0 items-center"
      aria-hidden="true"
    >
      <Mic size={large ? 32 : 22} strokeWidth={1.75} />
      <AudioLines size={large ? 23 : 15} strokeWidth={1.75} />
    </span>
  );
}

export default function SpeakCrispWordmark({
  className,
}: {
  className?: string;
}) {
  const { t } = useTranslation();
  return (
    <span className={`inline-flex items-center gap-2 ${className ?? ""}`}>
      <SpeakCrispMark />
      <strong className="hidden text-[17px] font-semibold tracking-tight min-[600px]:inline">
        {t("appName")}
      </strong>
    </span>
  );
}
