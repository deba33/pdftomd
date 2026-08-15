import { describe, expect, it } from "vitest";
import { buildConversionParams, markdownOutputName, UNKNOWN_PAGE_LIMIT, validationMaxPages } from "./conversion";
import { FileInfo } from "./types";

const file: FileInfo = {
  name: "Research.PDF",
  size: 1024,
  sizeFormatted: "1.00 KB",
  pageCount: null,
  path: String.raw`C:\docs\Research.PDF`,
};

describe("markdownOutputName", () => {
  it("replaces only a trailing PDF extension, case-insensitively", () => {
    expect(markdownOutputName("report.final.PDF")).toBe("report.final.md");
    expect(markdownOutputName("report.pdf.backup")).toBe("report.pdf.backup.md");
  });
});

describe("validationMaxPages", () => {
  it("uses the known positive page count", () => {
    expect(validationMaxPages(42)).toBe(42);
  });

  it("does not reject every range when the page count is unknown", () => {
    expect(validationMaxPages(null)).toBe(UNKNOWN_PAGE_LIMIT);
    expect(validationMaxPages(0)).toBe(UNKNOWN_PAGE_LIMIT);
  });
});

describe("buildConversionParams", () => {
  it("normalizes optional input and defaults overwrite to false", () => {
    expect(buildConversionParams(file, {
      pageRange: " 1-3 ",
      password: "secret",
      imageFormat: "jpeg",
      readingOrder: "off",
      ocrMode: "always",
    })).toEqual({
      filePath: file.path,
      pageRange: "1-3",
      password: "secret",
      imageFormat: "jpeg",
      readingOrder: "off",
      ocrMode: "always",
      overwrite: false,
    });
  });

  it("normalizes blank optional values to null", () => {
    const params = buildConversionParams(file, {
      pageRange: "   ",
      password: "",
      imageFormat: "png",
      readingOrder: "xycut",
      ocrMode: "auto",
    });
    expect(params.pageRange).toBeNull();
    expect(params.password).toBeNull();
  });
});
