import { useCallback, useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  OutputFormat,
  ImageFormat,
  ImageQuality,
  ValidationResult,
} from "../types";

interface ConversionSettingsProps {
  outputFormat: OutputFormat;
  pageRange: string;
  password: string;
  imageFormat: ImageFormat;
  imageQuality: ImageQuality;
  outputFolderName: string;
  pageRangeError: string | null;
  folderNameError: string | null;
  maxPages: number;
  disabled?: boolean;
  onOutputFormatChange: (format: OutputFormat) => void;
  onPageRangeChange: (range: string, error: string | null) => void;
  onPasswordChange: (password: string) => void;
  onImageFormatChange: (format: ImageFormat) => void;
  onImageQualityChange: (quality: ImageQuality) => void;
  onOutputFolderNameChange: (name: string, error: string | null) => void;
}

export function ConversionSettings({
  outputFormat,
  pageRange,
  password,
  imageFormat,
  imageQuality,
  outputFolderName,
  pageRangeError,
  folderNameError,
  maxPages,
  disabled = false,
  onOutputFormatChange,
  onPageRangeChange,
  onPasswordChange,
  onImageFormatChange,
  onImageQualityChange,
  onOutputFolderNameChange,
}: ConversionSettingsProps) {
  const pageRangeTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const folderNameTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  // Cleanup timers on unmount
  useEffect(() => {
    return () => {
      if (pageRangeTimerRef.current) clearTimeout(pageRangeTimerRef.current);
      if (folderNameTimerRef.current) clearTimeout(folderNameTimerRef.current);
    };
  }, []);

  const validatePageRange = useCallback(
    (range: string) => {
      if (pageRangeTimerRef.current) clearTimeout(pageRangeTimerRef.current);

      if (range.trim() === "") {
        onPageRangeChange(range, null);
        return;
      }

      pageRangeTimerRef.current = setTimeout(async () => {
        try {
          const result = await invoke<ValidationResult>("validate_page_range", {
            range,
            maxPages,
          });
          onPageRangeChange(range, result.valid ? null : result.error);
        } catch (err) {
          onPageRangeChange(
            range,
            err instanceof Error ? err.message : "Validation failed",
          );
        }
      }, 300);
    },
    [maxPages, onPageRangeChange],
  );

  const validateFolderName = useCallback(
    (name: string) => {
      if (folderNameTimerRef.current) clearTimeout(folderNameTimerRef.current);

      if (name.trim() === "") {
        onOutputFolderNameChange(name, null);
        return;
      }

      folderNameTimerRef.current = setTimeout(async () => {
        try {
          const result = await invoke<ValidationResult>(
            "validate_output_folder",
            { name },
          );
          onOutputFolderNameChange(name, result.valid ? null : result.error);
        } catch (err) {
          onOutputFolderNameChange(
            name,
            err instanceof Error ? err.message : "Validation failed",
          );
        }
      }, 300);
    },
    [onOutputFolderNameChange],
  );

  const handlePageRangeChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const value = e.target.value;
    onPageRangeChange(value, pageRangeError);
    validatePageRange(value);
  };

  const handleFolderNameChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const value = e.target.value;
    onOutputFolderNameChange(value, folderNameError);
    validateFolderName(value);
  };

  const isImageQualityDisabled = disabled || imageFormat === "png";

  return (
    <section aria-labelledby="conversion-settings-heading">
      <h2 id="conversion-settings-heading">Conversion Settings</h2>

      {/* Output Format */}
      <fieldset disabled={disabled}>
        <legend>Output Format</legend>
        <label>
          <input
            type="radio"
            name="outputFormat"
            value="markdown"
            checked={outputFormat === "markdown"}
            onChange={() => onOutputFormatChange("markdown")}
          />
          Markdown
        </label>
        <label>
          <input
            type="radio"
            name="outputFormat"
            value="html"
            checked={outputFormat === "html"}
            onChange={() => onOutputFormatChange("html")}
          />
          HTML
        </label>
        <label>
          <input
            type="radio"
            name="outputFormat"
            value="hybrid"
            checked={outputFormat === "hybrid"}
            onChange={() => onOutputFormatChange("hybrid")}
          />
          Hybrid
        </label>
      </fieldset>

      {/* Page Range */}
      <div>
        <label htmlFor="page-range">Page Range</label>
        <input
          id="page-range"
          type="text"
          value={pageRange}
          onChange={handlePageRangeChange}
          maxLength={500}
          placeholder="e.g. 1-5, 8, 10-12 (leave empty for all pages)"
          disabled={disabled}
          aria-invalid={pageRangeError ? true : undefined}
          aria-describedby={pageRangeError ? "page-range-error" : undefined}
        />
        {pageRangeError && (
          <p id="page-range-error" role="alert">
            {pageRangeError}
          </p>
        )}
      </div>

      {/* Password */}
      <div>
        <label htmlFor="pdf-password">Password</label>
        <input
          id="pdf-password"
          type="password"
          value={password}
          onChange={(e) => onPasswordChange(e.target.value)}
          maxLength={128}
          placeholder="Enter password for encrypted PDFs"
          disabled={disabled}
        />
      </div>

      {/* Image Format */}
      <fieldset disabled={disabled}>
        <legend>Image Format</legend>
        <label>
          <input
            type="radio"
            name="imageFormat"
            value="png"
            checked={imageFormat === "png"}
            onChange={() => onImageFormatChange("png")}
          />
          PNG
        </label>
        <label>
          <input
            type="radio"
            name="imageFormat"
            value="jpeg"
            checked={imageFormat === "jpeg"}
            onChange={() => onImageFormatChange("jpeg")}
          />
          JPEG
        </label>
        <label>
          <input
            type="radio"
            name="imageFormat"
            value="webp"
            checked={imageFormat === "webp"}
            onChange={() => onImageFormatChange("webp")}
          />
          WebP
        </label>
      </fieldset>

      {/* Image Quality */}
      <fieldset disabled={isImageQualityDisabled}>
        <legend>
          Image Quality{imageFormat === "png" ? " (N/A for PNG)" : ""}
        </legend>
        <label>
          <input
            type="radio"
            name="imageQuality"
            value="50"
            checked={imageQuality === 50}
            onChange={() => onImageQualityChange(50)}
          />
          50%
        </label>
        <label>
          <input
            type="radio"
            name="imageQuality"
            value="75"
            checked={imageQuality === 75}
            onChange={() => onImageQualityChange(75)}
          />
          75%
        </label>
        <label>
          <input
            type="radio"
            name="imageQuality"
            value="90"
            checked={imageQuality === 90}
            onChange={() => onImageQualityChange(90)}
          />
          90%
        </label>
        <label>
          <input
            type="radio"
            name="imageQuality"
            value="100"
            checked={imageQuality === 100}
            onChange={() => onImageQualityChange(100)}
          />
          100%
        </label>
      </fieldset>

      {/* Output Folder Name */}
      <div>
        <label htmlFor="output-folder-name">Output Folder Name</label>
        <input
          id="output-folder-name"
          type="text"
          value={outputFolderName}
          onChange={handleFolderNameChange}
          maxLength={200}
          placeholder="Output folder name"
          disabled={disabled}
          aria-invalid={folderNameError ? true : undefined}
          aria-describedby={folderNameError ? "folder-name-error" : undefined}
        />
        {folderNameError && (
          <p id="folder-name-error" role="alert">
            {folderNameError}
          </p>
        )}
      </div>
    </section>
  );
}
