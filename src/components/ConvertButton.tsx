import { invoke } from "@tauri-apps/api/core";
import { ConversionParams, ConversionResult } from "../types";

interface ConvertButtonProps {
  canConvert: boolean;
  isConverting: boolean;
  conversionParams: ConversionParams | null;
  onConversionStart: () => void;
  onConversionComplete: (result: ConversionResult) => void;
  onConversionError: (error: string) => void;
}

export function ConvertButton({
  canConvert,
  isConverting,
  conversionParams,
  onConversionStart,
  onConversionComplete,
  onConversionError,
}: ConvertButtonProps) {
  const handleConvert = async () => {
    if (!conversionParams) return;

    onConversionStart();
    try {
      const result = await invoke<ConversionResult>("start_conversion", {
        params: conversionParams,
      });
      onConversionComplete(result);
    } catch (error) {
      onConversionError(String(error));
    }
  };

  const isDisabled = !canConvert || isConverting;

  return (
    <button
      className="convert-button"
      onClick={handleConvert}
      disabled={isDisabled}
      aria-busy={isConverting}
    >
      {isConverting ? (
        <span className="spinner" aria-label="Converting...">
          ⏳ Converting...
        </span>
      ) : (
        "Convert"
      )}
    </button>
  );
}
