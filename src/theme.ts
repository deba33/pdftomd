export type AppTheme = "light" | "dark";

export const THEME_STORAGE_KEY = "pdf2md-theme";

export function resolveInitialTheme(
  storedTheme: string | null,
  prefersDark: boolean,
): AppTheme {
  if (storedTheme === "light" || storedTheme === "dark") return storedTheme;
  return prefersDark ? "dark" : "light";
}

export function getInitialTheme(): AppTheme {
  let storedTheme: string | null = null;
  try {
    storedTheme = window.localStorage.getItem(THEME_STORAGE_KEY);
  } catch {
    // A restricted webview may deny storage; the system preference still works.
  }
  return resolveInitialTheme(
    storedTheme,
    window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? false,
  );
}

export function applyTheme(theme: AppTheme): void {
  document.documentElement.dataset.theme = theme;
  document.documentElement.style.colorScheme = theme;
  try {
    window.localStorage.setItem(THEME_STORAGE_KEY, theme);
  } catch {
    // Theme remains active for this session when storage is unavailable.
  }
}
