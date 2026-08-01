import { invoke } from "@tauri-apps/api/core";
import { FileInfo } from "../types";

interface FileSelectorProps {
  selectedFile: FileInfo | null;
  onFileSelected: (file: FileInfo) => void;
  onError: (error: string) => void;
  disabled?: boolean;
  label?: string;
  prominent?: boolean;
}

export function FileSelector({
  selectedFile,
  onFileSelected,
  onError,
  disabled,
  label = "Select PDF",
  prominent = false,
}: FileSelectorProps) {
  const handleSelectFile = async () => {
    try {
      const fileInfo = await invoke<FileInfo | null>("select_pdf_file");
      if (fileInfo) onFileSelected(fileInfo);
    } catch (error) {
      onError(String(error));
    }
  };

  return (
    <div className={`file-selector${prominent ? " file-selector-prominent" : ""}`}>
      <button
        onClick={handleSelectFile}
        disabled={disabled}
        aria-label="Select a PDF file to convert"
      >
        <span aria-hidden="true">＋</span> {label}
      </button>
      {selectedFile && (
        <div className="file-info" aria-live="polite">
          <span className="file-name">{selectedFile.name}</span>
          <span className="file-size">{selectedFile.sizeFormatted}</span>
        </div>
      )}
    </div>
  );
}
