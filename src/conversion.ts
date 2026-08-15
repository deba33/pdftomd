import {
  ConversionParams,
  FileInfo,
  ImageFormat,
  OcrMode,
  ReadingOrder,
} from "./types";

export const UNKNOWN_PAGE_LIMIT = 0xffff_ffff;

export function markdownOutputName(fileName: string): string {
  return `${fileName.replace(/\.pdf$/i, "")}.md`;
}

export function validationMaxPages(pageCount: number | null): number {
  return pageCount !== null && Number.isInteger(pageCount) && pageCount > 0
    ? Math.min(pageCount, UNKNOWN_PAGE_LIMIT)
    : UNKNOWN_PAGE_LIMIT;
}

interface ConversionOptions {
  pageRange: string;
  password: string;
  imageFormat: ImageFormat;
  readingOrder: ReadingOrder;
  ocrMode: OcrMode;
}

export function buildConversionParams(
  file: FileInfo,
  options: ConversionOptions,
): ConversionParams {
  return {
    filePath: file.path,
    pageRange: options.pageRange.trim() || null,
    password: options.password || null,
    imageFormat: options.imageFormat,
    readingOrder: options.readingOrder,
    ocrMode: options.ocrMode,
    overwrite: false,
  };
}
