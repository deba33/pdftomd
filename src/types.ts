export type ImageFormat = "png" | "jpeg";
export type ReadingOrder = "xycut" | "off";
export type OcrMode = "auto" | "always" | "off";

export interface FileInfo {
  name: string;
  size: number;
  sizeFormatted: string;
  pageCount: number | null;
  path: string;
}

export interface ConversionParams {
  filePath: string;
  pageRange: string | null;
  password: string | null;
  imageFormat: ImageFormat;
  readingOrder: ReadingOrder;
  ocrMode: OcrMode;
  overwrite: boolean;
}

export interface ConversionResult {
  success: boolean;
  outputPath: string;
  error: string | null;
}

export interface ConsoleMessage {
  timestamp: number;
  level: "info" | "warning" | "error";
  message: string;
}

export interface ValidationResult {
  valid: boolean;
  error: string | null;
}

export type AppScreen = "upload" | "options" | "workspace";
export type MarkdownViewMode = "source" | "preview";
