import { AppTheme } from "./theme";

export function monacoTheme(theme: AppTheme): "vs" | "vs-dark" {
  return theme === "dark" ? "vs-dark" : "vs";
}
