import { useCallback, useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { validationMaxPages } from "../conversion";
import { ImageFormat, ReadingOrder, ValidationResult } from "../types";

interface ConversionSettingsProps {
  pageRange: string;
  password: string;
  imageFormat: ImageFormat;
  readingOrder: ReadingOrder;
  pageRangeError: string | null;
  maxPages: number | null;
  disabled?: boolean;
  onPageRangeChange: (
    range: string,
    error: string | null,
    pending: boolean,
  ) => void;
  onPasswordChange: (password: string) => void;
  onImageFormatChange: (format: ImageFormat) => void;
  onReadingOrderChange: (readingOrder: ReadingOrder) => void;
}

export function ConversionSettings({
  pageRange,
  password,
  imageFormat,
  readingOrder,
  pageRangeError,
  maxPages,
  disabled = false,
  onPageRangeChange,
  onPasswordChange,
  onImageFormatChange,
  onReadingOrderChange,
}: ConversionSettingsProps) {
  const timerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const validationRef = useRef(0);

  useEffect(
    () => () => {
      if (timerRef.current) clearTimeout(timerRef.current);
      validationRef.current += 1;
    },
    [],
  );

  const validatePageRange = useCallback(
    (range: string) => {
      const validationId = ++validationRef.current;
      if (timerRef.current) clearTimeout(timerRef.current);

      if (range.trim() === "") {
        onPageRangeChange(range, null, false);
        return;
      }

      timerRef.current = setTimeout(async () => {
        try {
          const result = await invoke<ValidationResult>("validate_page_range", {
            range,
            maxPages: validationMaxPages(maxPages),
          });
          if (validationId === validationRef.current) {
            onPageRangeChange(range, result.valid ? null : result.error, false);
          }
        } catch (error) {
          if (validationId === validationRef.current) {
            onPageRangeChange(
              range,
              error instanceof Error ? error.message : "Validation failed",
              false,
            );
          }
        }
      }, 300);
    },
    [maxPages, onPageRangeChange],
  );

  const handlePageRangeChange = (event: React.ChangeEvent<HTMLInputElement>) => {
    const value = event.target.value;
    onPageRangeChange(value, pageRangeError, true);
    validatePageRange(value);
  };

  return (
    <section className="conversion-settings" aria-labelledby="settings-title">
      <div className="section-heading">
        <span className="step-number">2</span>
        <div>
          <h2 id="settings-title">Conversion options</h2>
          <p>Choose how the PDF should be read and exported.</p>
        </div>
      </div>

      <div className="settings-grid">
        <div className="setting-group setting-wide">
          <fieldset disabled={disabled}>
            <legend>Reading order</legend>
            <div className="choice-cards">
              <label className={readingOrder === "xycut" ? "choice active" : "choice"}>
                <input
                  type="radio"
                  name="readingOrder"
                  checked={readingOrder === "xycut"}
                  onChange={() => onReadingOrderChange("xycut")}
                />
                <span>
                  <strong>Detect page layout</strong>
                  <small>Best for multi-column documents</small>
                </span>
              </label>
              <label className={readingOrder === "off" ? "choice active" : "choice"}>
                <input
                  type="radio"
                  name="readingOrder"
                  checked={readingOrder === "off"}
                  onChange={() => onReadingOrderChange("off")}
                />
                <span>
                  <strong>Use PDF internal order</strong>
                  <small>Use when detected columns are mixed</small>
                </span>
              </label>
            </div>
          </fieldset>
        </div>

        <div className="setting-group">
          <label className="text-label" htmlFor="page-range">Page range</label>
          <input
            id="page-range"
            type="text"
            value={pageRange}
            onChange={handlePageRangeChange}
            maxLength={500}
            placeholder="All pages, or 1-5, 8, 10-12"
            disabled={disabled}
            aria-invalid={pageRangeError ? true : undefined}
            aria-describedby={pageRangeError ? "page-range-error" : "page-range-help"}
          />
          {pageRangeError ? (
            <p id="page-range-error" className="validation-error" role="alert">{pageRangeError}</p>
          ) : (
            <p id="page-range-help" className="setting-help">Leave empty to convert the full document.</p>
          )}
        </div>

        <div className="setting-group">
          <label className="text-label" htmlFor="pdf-password">PDF password</label>
          <input
            id="pdf-password"
            type="password"
            value={password}
            onChange={(event) => onPasswordChange(event.target.value)}
            maxLength={128}
            placeholder="Only for protected PDFs"
            disabled={disabled}
          />
          <p className="setting-help">The password is used only for this conversion.</p>
        </div>

        <div className="setting-group setting-wide">
          <fieldset disabled={disabled}>
            <legend>Extracted image format</legend>
            <div className="inline-options">
              <label><input type="radio" name="imageFormat" checked={imageFormat === "png"} onChange={() => onImageFormatChange("png")} /> PNG</label>
              <label><input type="radio" name="imageFormat" checked={imageFormat === "jpeg"} onChange={() => onImageFormatChange("jpeg")} /> JPEG</label>
            </div>
          </fieldset>
        </div>
      </div>
    </section>
  );
}
