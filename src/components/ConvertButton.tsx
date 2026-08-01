import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { markdownOutputName } from "../conversion";
import { ConversionParams, ConversionResult } from "../types";

interface ConvertButtonProps {
  fileName: string;
  canConvert: boolean;
  isConverting: boolean;
  conversionParams: ConversionParams | null;
  onConversionStart: () => void;
  onConversionComplete: (result: ConversionResult) => void | Promise<void>;
  onConversionError: (error: string) => void;
}

export function ConvertButton({
  fileName,
  canConvert,
  isConverting,
  conversionParams,
  onConversionStart,
  onConversionComplete,
  onConversionError,
}: ConvertButtonProps) {
  const [isCheckingOutput, setIsCheckingOutput] = useState(false);

  const handleConvert = async () => {
    if (!conversionParams) return;

    setIsCheckingOutput(true);
    try {
      const outputExists = await invoke<boolean>("check_output_file_exists", {
        filePath: conversionParams.filePath,
      });
      if (
        outputExists &&
        !window.confirm(
          `${markdownOutputName(fileName)} already exists beside this PDF. Replace it?`,
        )
      ) {
        return;
      }

      onConversionStart();
      const result = await invoke<ConversionResult>("start_conversion", {
        params: { ...conversionParams, overwrite: outputExists },
      });
      await onConversionComplete(result);
    } catch (error) {
      onConversionError(String(error));
    } finally {
      setIsCheckingOutput(false);
    }
  };

  const disabled = !canConvert || isConverting || isCheckingOutput;
  return (
    <button className="convert-button" onClick={handleConvert} disabled={disabled} aria-busy={isConverting}>
      {isConverting ? "Converting and preparing preview…" : isCheckingOutput ? "Checking destination…" : "Convert to Markdown"}
    </button>
  );
}
