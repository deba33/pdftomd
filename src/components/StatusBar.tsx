import { ConversionResult } from "../types";

interface StatusBarProps {
  result: ConversionResult | null;
}

export function StatusBar({ result }: StatusBarProps) {
  if (!result) return null;

  if (result.success) {
    return (
      <div className="status-bar status-success" role="status">
        <span>✅ Conversion complete! Output saved to: </span>
        <span className="output-path">{result.outputPath}</span>
      </div>
    );
  }

  return (
    <div className="status-bar status-error" role="alert">
      <span>❌ Conversion failed: </span>
      <span className="error-detail">{result.error}</span>
    </div>
  );
}
