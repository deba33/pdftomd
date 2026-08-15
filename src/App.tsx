import { useCallback, useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { ConsoleLog } from "./components/ConsoleLog";
import { ConversionSettings } from "./components/ConversionSettings";
import { ConversionWorkspace } from "./components/ConversionWorkspace";
import { ConvertButton } from "./components/ConvertButton";
import { FileSelector } from "./components/FileSelector";
import { StatusBar } from "./components/StatusBar";
import { ThemeToggle } from "./components/ThemeToggle";
import { buildConversionParams, markdownOutputName } from "./conversion";
import { applyTheme, getInitialTheme } from "./theme";
import { AppScreen, ConsoleMessage, ConversionResult, FileInfo, ImageFormat, OcrMode, ReadingOrder } from "./types";

interface WorkspaceState {
  pdfUrl: string;
  markdown: string;
  outputPath: string;
}

function App() {
  const [theme, setTheme] = useState(getInitialTheme);
  const [screen, setScreen] = useState<AppScreen>("upload");
  const [selectedFile, setSelectedFile] = useState<FileInfo | null>(null);
  const [pageRange, setPageRange] = useState("");
  const [password, setPassword] = useState("");
  const [imageFormat, setImageFormat] = useState<ImageFormat>("png");
  const [readingOrder, setReadingOrder] = useState<ReadingOrder>("xycut");
  const [ocrMode, setOcrMode] = useState<OcrMode>("auto");
  const [pageRangeError, setPageRangeError] = useState<string | null>(null);
  const [pageRangePending, setPageRangePending] = useState(false);
  const [isConverting, setIsConverting] = useState(false);
  const [conversionResult, setConversionResult] = useState<ConversionResult | null>(null);
  const [workspace, setWorkspace] = useState<WorkspaceState | null>(null);
  const [consoleVisible, setConsoleVisible] = useState(false);
  const [consoleMessages, setConsoleMessages] = useState<ConsoleMessage[]>([]);

  useEffect(() => {
    applyTheme(theme);
  }, [theme]);

  const toggleTheme = useCallback(() => {
    setTheme((current) => current === "dark" ? "light" : "dark");
  }, []);

  useEffect(() => {
    const unlisten = listen<{ timestamp: number; level: string; message: string }>(
      "conversion-progress",
      (event) => {
        const message = {
          ...event.payload,
          level: event.payload.level as ConsoleMessage["level"],
        };
        setConsoleMessages((current) => [...current, message].slice(-10_000));
      },
    );
    return () => { void unlisten.then((stop) => stop()); };
  }, []);

  useEffect(() => {
    const pdfUrl = workspace?.pdfUrl;
    return () => { if (pdfUrl) URL.revokeObjectURL(pdfUrl); };
  }, [workspace?.pdfUrl]);

  const conversionParams = useMemo(
    () => selectedFile ? buildConversionParams(selectedFile, { pageRange, password, imageFormat, readingOrder, ocrMode }) : null,
    [selectedFile, pageRange, password, imageFormat, readingOrder, ocrMode],
  );
  const canConvert = Boolean(selectedFile && !pageRangeError && !pageRangePending && !isConverting);

  const resetOptions = useCallback(() => {
    setPageRange("");
    setPassword("");
    setImageFormat("png");
    setReadingOrder("xycut");
    setOcrMode("auto");
    setPageRangeError(null);
    setPageRangePending(false);
    setConversionResult(null);
    setConsoleMessages([]);
    setConsoleVisible(false);
  }, []);

  const handleFileSelected = useCallback((file: FileInfo) => {
    setSelectedFile(file);
    setWorkspace(null);
    resetOptions();
    setScreen("options");
  }, [resetOptions]);

  const handleConversionComplete = useCallback(async (result: ConversionResult) => {
    setConversionResult(result);
    if (!result.success || !selectedFile) {
      setIsConverting(false);
      return;
    }

    const [pdfBytes, markdown] = await Promise.all([
      invoke<ArrayBuffer>("read_pdf_preview", { filePath: selectedFile.path }),
      invoke<string>("read_markdown_output", { filePath: selectedFile.path }),
    ]);
    const pdfUrl = URL.createObjectURL(new Blob([pdfBytes], { type: "application/pdf" }));
    setWorkspace({ pdfUrl, markdown, outputPath: result.outputPath });
    setScreen("workspace");
    setIsConverting(false);
  }, [selectedFile]);

  const handleConversionError = useCallback((error: string) => {
    setIsConverting(false);
    setConversionResult({ success: false, outputPath: "", error });
  }, []);

  const chooseAnother = useCallback(() => {
    setWorkspace(null);
    setSelectedFile(null);
    resetOptions();
    setScreen("upload");
  }, [resetOptions]);

  if (screen === "workspace" && selectedFile && workspace) {
    return (
      <ConversionWorkspace
        file={selectedFile}
        pdfUrl={workspace.pdfUrl}
        markdown={workspace.markdown}
        outputPath={workspace.outputPath}
        theme={theme}
        onThemeToggle={toggleTheme}
        onChooseAnother={chooseAnother}
        onBackToOptions={() => setScreen("options")}
      />
    );
  }

  if (screen === "upload") {
    return (
      <main className="upload-screen">
        <ThemeToggle theme={theme} onToggle={toggleTheme} floating />
        <div className="ambient ambient-one" />
        <div className="ambient ambient-two" />
        <section className="upload-card">
          <div className="brand"><span className="brand-mark">M</span><strong>PDF2MD</strong></div>
          <span className="eyebrow">Desktop PDF conversion</span>
          <h1>Turn PDFs into clean, workable Markdown.</h1>
          <p className="upload-intro">Your document stays on this computer. Select a PDF, tune the reading order, then compare the result beside the original.</p>
          <FileSelector
            selectedFile={null}
            onFileSelected={handleFileSelected}
            onError={(error) => window.alert(error)}
            label="Upload PDF"
            prominent
          />
          <p className="privacy-note">Local conversion · PDF files only</p>
        </section>
      </main>
    );
  }

  return (
    <main className="options-screen">
      <header className="options-header">
        <div className="brand"><span className="brand-mark">M</span><strong>PDF2MD</strong></div>
        <div className="options-header-actions">
          <ThemeToggle theme={theme} onToggle={toggleTheme} />
          <span className="step-label">Step 2 of 2 · Configure</span>
        </div>
      </header>
      <section className="options-card">
        <div className="selected-file-card">
          <div className="pdf-icon">PDF</div>
          <div><strong>{selectedFile?.name}</strong><span>{selectedFile?.sizeFormatted} · Output: {selectedFile ? markdownOutputName(selectedFile.name) : ""}</span></div>
          <FileSelector selectedFile={null} onFileSelected={handleFileSelected} onError={(error) => window.alert(error)} disabled={isConverting} label="Change" />
        </div>

        <ConversionSettings
          key={selectedFile?.path}
          pageRange={pageRange}
          password={password}
          imageFormat={imageFormat}
          readingOrder={readingOrder}
          ocrMode={ocrMode}
          pageRangeError={pageRangeError}
          maxPages={selectedFile?.pageCount ?? null}
          disabled={isConverting}
          onPageRangeChange={(range, error, pending) => { setPageRange(range); setPageRangeError(error); setPageRangePending(pending); }}
          onPasswordChange={setPassword}
          onImageFormatChange={setImageFormat}
          onReadingOrderChange={setReadingOrder}
          onOcrModeChange={setOcrMode}
        />

        <div className="destination-note"><span aria-hidden="true">↳</span><p><strong>Saved beside the PDF</strong><br />No output folder is created. The Markdown file uses the PDF's name.</p></div>
        <ConvertButton
          fileName={selectedFile?.name ?? "document.pdf"}
          canConvert={canConvert}
          isConverting={isConverting}
          conversionParams={conversionParams}
          onConversionStart={() => { setIsConverting(true); setConversionResult(null); setConsoleMessages([]); }}
          onConversionComplete={handleConversionComplete}
          onConversionError={handleConversionError}
        />
        <StatusBar result={conversionResult} />
        <ConsoleLog visible={consoleVisible} messages={consoleMessages} onToggle={setConsoleVisible} />
      </section>
    </main>
  );
}

export default App;
