import { AppTheme } from "../theme";

interface ThemeToggleProps {
  theme: AppTheme;
  onToggle: () => void;
  floating?: boolean;
}

export function ThemeToggle({ theme, onToggle, floating = false }: ThemeToggleProps) {
  const nextTheme = theme === "dark" ? "light" : "dark";
  return (
    <button
      type="button"
      className={"theme-toggle" + (floating ? " floating" : "")}
      onClick={onToggle}
      aria-label={`Switch to ${nextTheme} mode`}
      title={`Switch to ${nextTheme} mode`}
    >
      <span aria-hidden="true">{theme === "dark" ? "☀" : "☾"}</span>
      {theme === "dark" ? "Light" : "Dark"}
    </button>
  );
}
