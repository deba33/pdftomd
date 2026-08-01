export const MIN_SPLIT_PERCENT = 25;
export const MAX_SPLIT_PERCENT = 75;

export function clampSplitPercent(value: number): number {
  return Math.min(MAX_SPLIT_PERCENT, Math.max(MIN_SPLIT_PERCENT, value));
}

export function normalizeMarkdownAssetPath(source: string): string | null {
  const cleanSource = source.split(/[?#]/, 1)[0].trim().replace(/\\/g, "/");
  if (!cleanSource || /^(?:[a-z][a-z\d+.-]*:|\/)/i.test(cleanSource)) return null;

  try {
    const decoded = decodeURIComponent(cleanSource);
    if (decoded.split("/").some((part) => part === "..")) return null;
    return decoded.replace(/^\.\//, "");
  } catch {
    return null;
  }
}

export function imageMimeType(path: string): string {
  const extension = path.split(".").pop()?.toLowerCase();
  if (extension === "jpg" || extension === "jpeg") return "image/jpeg";
  if (extension === "gif") return "image/gif";
  if (extension === "webp") return "image/webp";
  return "image/png";
}
