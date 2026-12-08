import mark from "../../../src-tauri/icons/64x64.png";
import { useTranslation } from "react-i18next";

export default function SpeakCrispWordmark({
  width,
  compact = false,
  className,
}: {
  width?: number;
  compact?: boolean;
  className?: string;
}) {
  const { t } = useTranslation();
  return (
    <span
      style={{ width }}
      className={`inline-flex items-center gap-2 ${className ?? ""}`}
    >
      {compact && (
        <img src={mark} alt="" className="size-7 shrink-0 rounded-md" />
      )}
      <strong
        className={`text-[17px] font-semibold tracking-tight ${compact ? "hidden min-[600px]:inline" : ""}`}
      >
        {t("appName")}
      </strong>
    </span>
  );
}
