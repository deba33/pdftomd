export type OutputFormat = "markdown" | "html" | "hybrid";
export type ImageFormat = "png" | "jpeg" | "webp";
export type ImageQuality = 50 | 75 | 90 | 100;

export interface FileInfo {
  name: string;
  size: number;
  sizeFormatted: string;
  pageCount: number;
  path: string;
}

export interface ConversionParams {
  filePath: string;
  outputFormat: OutputFormat;
  pageRange: string | null;
  password: string | null;
  imageFormat: ImageFormat;
  imageQuality: ImageQuality;
  outputFolderName: string;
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

export interface AppState {
  // File state
  selectedFile: FileInfo | null;

  // Settings state
  outputFormat: OutputFormat;
  pageRange: string;
  password: string;
  imageFormat: ImageFormat;
  imageQuality: ImageQuality;
  outputFolderName: string;

  // Validation state
  pageRangeError: string | null;
  folderNameError: string | null;

  // Conversion state
  isConverting: boolean;
  conversionResult: ConversionResult | null;

  // Console log state
  consoleVisible: boolean;
  consoleMessages: ConsoleMessage[];
}
