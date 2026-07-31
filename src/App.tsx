import { useState, useCallback, useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import { FileSelector } from "./components/FileSelector";
import { ConversionSettings } from "./components/ConversionSettings";
import { ConvertButton } from "./components/ConvertButton";
import { ConsoleLog } from "./components/ConsoleLog";
import { StatusBar } from "./components/StatusBar";
import {
  FileInfo,
  ConversionResult,
  ConversionParams,
  ConsoleMessage,
  OutputFormat,
  ImageFormat,
  ImageQuality,
} from "./types";

function App() {
  // File state
  const [selectedFile, setSelectedFile] = useState<FileInfo | null>(null);

  // Settings state — defaults per requirements: Markdown, PNG, 90%, console off
  const [outputFormat, setOutputFormat] = useState<OutputFormat>("markdown");
  const [pageRange, setPageRange] = useState("");
  const [password, setPassword] = useState("");
  const [imageFormat, setImageFormat] = useState<ImageFormat>("png");
  const [imageQuality, setImageQuality] = useState<ImageQuality>(90);
  const [outputFolderName, setOutputFolderName] = useState("");

  // Validation state
  const [pageRangeError, setPageRangeError] = useState<string | null>(null);
  const [folderNameError, setFolderNameError] = useState<string | null>(null);

  // Conversion state
  const [isConverting, setIsConverting] = useState(false);
  const [conversionResult, setConversionResult] =
    useState<ConversionResult | null>(null);

  // Console log state — default hidden (Requirement 5.2)
  const [consoleVisible, setConsoleVisible] = useState(false);
  const [consoleMessages, setConsoleMessages] = useState<ConsoleMessage[]>([]);

  // Overwrite confirmation state
  const [showOverwriteDialog, setShowOverwriteDialog] = useState(false);
  const [pendingConversionParams, setPendingConversionParams] =
    useState<ConversionParams | null>(null);

  // Listen for conversion-progress events from Tauri backend (Requirement 5.3, 9.4)
  useEffect(() => {
    const unlisten = listen<{
      timestamp: number;
      level: string;
      message: string;
    }>("conversion-progress", (event) => {
      const { timestamp, level, message } = event.payload;
      setConsoleMessages((prev) => {
        const newMessages = [
          ...prev,
          {
            timestamp,
            level: level as "info" | "warning" | "error",
            message,
          },
        ];
        // Cap at 10,000 messages (Requirement 5.3)
        if (newMessages.length > 10000) {
          return newMessages.slice(newMessages.length - 10000);
        }
        return newMessages;
      });
    });

    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  // Computed: Convert button enabled when file loaded and no validation errors
  const canConvert =
    selectedFile !== null &&
    pageRangeError === null &&
    folderNameError === null &&
    !isConverting;

  // Build conversion params from current state
  const conversionParams: ConversionParams | null = selectedFile
    ? {
        filePath: selectedFile.path,
        outputFormat,
        pageRange: pageRange.trim() || null,
        password: password || null,
        imageFormat,
        imageQuality,
        outputFolderName:
          outputFolderName || selectedFile.name.replace(/\.pdf$/i, ""),
      }
    : null;

  // Handlers
  const handleFileSelected = useCallback((file: FileInfo) => {
    setSelectedFile(file);
    setOutputFolderName(file.name.replace(/\.pdf$/i, ""));
    setConversionResult(null);
  }, []);

  const handleFileError = useCallback((error: string) => {
    alert(error);
  }, []);

  const handlePageRangeChange = useCallback(
    (range: string, error: string | null) => {
      setPageRange(range);
      setPageRangeError(error);
    },
    [],
  );

  const handleOutputFolderNameChange = useCallback(
    (name: string, error: string | null) => {
      setOutputFolderName(name);
      setFolderNameError(error);
    },
    [],
  );

  const handleConversionStart = useCallback(() => {
    setIsConverting(true);
    setConversionResult(null);
    setConsoleMessages([]); // Clear console for new conversion (Requirement 5.5)
  }, []);

  const handleOverwriteConfirm = useCallback(() => {
    setShowOverwriteDialog(false);
    setPendingConversionParams(null);
    // Proceed with conversion — the ConvertButton will handle the IPC call
    setIsConverting(true);
    setConversionResult(null);
    setConsoleMessages([]);
  }, []);

  const handleOverwriteCancel = useCallback(() => {
    setShowOverwriteDialog(false);
    setPendingConversionParams(null);
  }, []);

  const handleConversionComplete = useCallback((result: ConversionResult) => {
    setIsConverting(false);
    setConversionResult(result);
  }, []);

  const handleConversionError = useCallback((error: string) => {
    setIsConverting(false);
    setConversionResult({
      success: false,
      outputPath: "",
      error,
    });
  }, []);

  return (
    <main className="app">
      <h1>PDF Converter</h1>

      <FileSelector
        selectedFile={selectedFile}
        onFileSelected={handleFileSelected}
        onError={handleFileError}
        disabled={isConverting}
      />

      <ConversionSettings
        outputFormat={outputFormat}
        pageRange={pageRange}
        password={password}
        imageFormat={imageFormat}
        imageQuality={imageQuality}
        outputFolderName={outputFolderName}
        pageRangeError={pageRangeError}
        folderNameError={folderNameError}
        maxPages={selectedFile?.pageCount ?? 9999}
        disabled={isConverting}
        onOutputFormatChange={setOutputFormat}
        onPageRangeChange={handlePageRangeChange}
        onPasswordChange={setPassword}
        onImageFormatChange={setImageFormat}
        onImageQualityChange={setImageQuality}
        onOutputFolderNameChange={handleOutputFolderNameChange}
      />

      <ConvertButton
        canConvert={canConvert}
        isConverting={isConverting}
        conversionParams={conversionParams}
        onConversionStart={handleConversionStart}
        onConversionComplete={handleConversionComplete}
        onConversionError={handleConversionError}
      />

      <StatusBar result={conversionResult} />

      <ConsoleLog
        visible={consoleVisible}
        messages={consoleMessages}
        onToggle={setConsoleVisible}
      />

      {/* Overwrite confirmation dialog (Requirement 8.7) */}
      {showOverwriteDialog && (
        <div
          className="dialog-overlay"
          role="dialog"
          aria-modal="true"
          aria-labelledby="overwrite-dialog-title"
        >
          <div className="dialog">
            <h2 id="overwrite-dialog-title">Folder Already Exists</h2>
            <p>
              The output folder &ldquo;
              {pendingConversionParams?.outputFolderName ||
                selectedFile?.name.replace(/\.pdf$/i, "")}
              &rdquo; already exists. Do you want to overwrite its contents?
            </p>
            <div className="dialog-actions">
              <button onClick={handleOverwriteCancel}>Cancel</button>
              <button onClick={handleOverwriteConfirm} autoFocus>
                Overwrite
              </button>
            </div>
          </div>
        </div>
      )}
    </main>
  );
}

export default App;
