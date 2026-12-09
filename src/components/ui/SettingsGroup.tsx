import React from "react";

interface SettingsGroupProps {
  title?: string;
  description?: string;
  icon?: React.ReactNode;
  children: React.ReactNode;
}

export const SettingsGroup: React.FC<SettingsGroupProps> = ({
  title,
  description,
  icon,
  children,
}) => {
  return (
    <section className="glass-surface glass-settings-group">
      {title && (
        <header className="glass-group-header">
          <h2 className="flex items-center gap-2.5 text-lg font-semibold tracking-tight">
            {icon && (
              <span className="glass-group-icon" aria-hidden="true">
                {icon}
              </span>
            )}
            <span>{title}</span>
          </h2>
          {description && (
            <p className="text-xs text-ink-3 mt-1">{description}</p>
          )}
        </header>
      )}
      <div className="divide-y divide-line">{children}</div>
    </section>
  );
};
