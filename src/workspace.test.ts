import { describe, expect, it } from "vitest";
import { clampSplitPercent, imageMimeType, normalizeMarkdownAssetPath } from "./workspace";

describe("clampSplitPercent", () => {
  it("keeps both panes usable", () => {
    expect(clampSplitPercent(10)).toBe(25);
    expect(clampSplitPercent(58)).toBe(58);
    expect(clampSplitPercent(90)).toBe(75);
  });
});

describe("normalizeMarkdownAssetPath", () => {
  it("normalizes safe relative image links", () => {
    expect(normalizeMarkdownAssetPath("./image/page%201.png?cache=1")).toBe("image/page 1.png");
    expect(normalizeMarkdownAssetPath(String.raw`example_images\chart.png`)).toBe("example_images/chart.png");
  });

  it("rejects URLs, absolute paths, malformed encoding, and traversal", () => {
    expect(normalizeMarkdownAssetPath("https://example.com/image.png")).toBeNull();
    expect(normalizeMarkdownAssetPath("/etc/secret.png")).toBeNull();
    expect(normalizeMarkdownAssetPath("../secret.png")).toBeNull();
    expect(normalizeMarkdownAssetPath("image/%ZZ.png")).toBeNull();
  });
});

describe("imageMimeType", () => {
  it("maps supported formats", () => {
    expect(imageMimeType("chart.JPG")).toBe("image/jpeg");
    expect(imageMimeType("chart.webp")).toBe("image/webp");
    expect(imageMimeType("chart.png")).toBe("image/png");
  });
});
