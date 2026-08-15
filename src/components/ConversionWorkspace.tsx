import { lazy, Suspense, useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import Markdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { FileInfo, MarkdownViewMode } from "../types";
import { AppTheme } from "../theme";
import { clampSplitPercent, imageMimeType, normalizeMarkdownAssetPath } from "../workspace";
import { ThemeToggle } from "./ThemeToggle";

const MarkdownEditor = lazy(async () => {
  const module = await import("./MarkdownEditor");
  return { default: module.MarkdownEditor };
});

interface MarkdownImageProps {
  filePath: string;
  src?: string;
  alt?: string;
}

function MarkdownImage({ filePath, src, alt }: MarkdownImageProps) {
  const [url, setUrl] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let currentUrl: string | null = null;
    let cancelled = false;
    const relativePath = src ? normalizeMarkdownAssetPath(src) : null;
    if (!relativePath) {
      setFailed(true);
      return;
    }

    void invoke<ArrayBuffer>("read_output_asset", { filePath, relativePath })
      .then((bytes) => {
        if (cancelled) return;
        currentUrl = URL.createObjectURL(new Blob([bytes], { type: imageMimeType(relativePath) }));
        setUrl(currentUrl);
      })
      .catch(() => {
        if (!cancelled) setFailed(true);
      });

    return () => {
      cancelled = true;
      if (currentUrl) URL.revokeObjectURL(currentUrl);
    };
  }, [filePath, src]);

  if (failed) return <span className="image-placeholder">Image unavailable: {alt || src}</span>;
  if (!url) return <span className="image-placeholder">Loading image…</span>;
  return <img src={url} alt={alt ?? ""} />;
}

interface ConversionWorkspaceProps {
  file: FileInfo;
  pdfUrl: string;
  markdown: string;
  outputPath: string;
  theme: AppTheme;
  onThemeToggle: () => void;
  onChooseAnother: () => void;
  onBackToOptions: () => void;
}

type SaveState = "idle" | "saving" | "saved" | "error";

export function ConversionWorkspace({ file, pdfUrl, markdown, outputPath, theme, onThemeToggle, onChooseAnother, onBackToOptions }: ConversionWorkspaceProps) {
  const [viewMode, setViewMode] = useState<MarkdownViewMode>("preview");
  const [splitPercent, setSplitPercent] = useState(50);
  const [dragging, setDragging] = useState(false);
  const [draftMarkdown, setDraftMarkdown] = useState(markdown);
  const [savedMarkdown, setSavedMarkdown] = useState(markdown);
  const [saveState, setSaveState] = useState<SaveState>("idle");
  const [saveError, setSaveError] = useState<string | null>(null);
  const splitRef = useRef<HTMLDivElement>(null);
  const saveInFlightRef = useRef(false);
  const isDirty = draftMarkdown !== savedMarkdown;

  useEffect(() => {
    setDraftMarkdown(markdown);
    setSavedMarkdown(markdown);
    setSaveState("idle");
    setSaveError(null);
  }, [markdown, outputPath]);

  const saveMarkdown = useCallback(async () => {
    if (!isDirty || saveInFlightRef.current) return;
    const contentToSave = draftMarkdown;
    saveInFlightRef.current = true;
    setSaveState("saving");
    setSaveError(null);
    try {
      await invoke("save_markdown_output", {
        filePath: file.path,
        markdown: contentToSave,
      });
      setSavedMarkdown(contentToSave);
      setSaveState("saved");
    } catch (error) {
      setSaveState("error");
      setSaveError(String(error));
    } finally {
      saveInFlightRef.current = false;
    }
  }, [draftMarkdown, file.path, isDirty]);

  useEffect(() => {
    const handleSaveShortcut = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "s") {
        event.preventDefault();
        void saveMarkdown();
      }
    };
    window.addEventListener("keydown", handleSaveShortcut);
    return () => window.removeEventListener("keydown", handleSaveShortcut);
  }, [saveMarkdown]);

  useEffect(() => {
    if (!isDirty) return;
    const warnBeforeClose = (event: BeforeUnloadEvent) => {
      event.preventDefault();
    };
    window.addEventListener("beforeunload", warnBeforeClose);
    return () => window.removeEventListener("beforeunload", warnBeforeClose);
  }, [isDirty]);

  const navigateAway = useCallback((action: () => void) => {
    if (!isDirty || window.confirm("Discard the unsaved Markdown changes?")) action();
  }, [isDirty]);

  useEffect(() => {
    if (!dragging) return;
    const move = (event: PointerEvent) => {
      const bounds = splitRef.current?.getBoundingClientRect();
      if (!bounds) return;
      setSplitPercent(clampSplitPercent(((event.clientX - bounds.left) / bounds.width) * 100));
    };
    const stop = () => setDragging(false);
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", stop);
    return () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", stop);
    };
  }, [dragging]);

  return (
    <main className={`workspace${dragging ? " is-resizing" : ""}`}>
      <header className="workspace-header">
        <div className="brand compact"><span className="brand-mark">M</span><strong>PDF2MD</strong></div>
        <div className="workspace-file"><strong>{file.name}</strong><span title={outputPath}>{outputPath}</span></div>
        <div className="workspace-actions">
          <ThemeToggle theme={theme} onToggle={onThemeToggle} />
          <button className="secondary-button" onClick={() => navigateAway(onBackToOptions)}>Options</button>
          <button className="primary-button small" onClick={() => navigateAway(onChooseAnother)}>New PDF</button>
        </div>
      </header>

      <div
        className="split-workspace"
        ref={splitRef}
        style={{ gridTemplateColumns: `${splitPercent}% 10px minmax(0, 1fr)` }}
      >
        <section className="document-pane" aria-label="PDF document">
          <div className="pane-heading"><span>PDF document</span><small>{file.sizeFormatted}</small></div>
          <iframe src={pdfUrl} title={`PDF preview of ${file.name}`} />
        </section>

        <div
          className="split-divider"
          role="separator"
          aria-label="Resize PDF and Markdown panels"
          aria-orientation="vertical"
          aria-valuemin={25}
          aria-valuemax={75}
          aria-valuenow={Math.round(splitPercent)}
          tabIndex={0}
          onPointerDown={(event) => { event.currentTarget.setPointerCapture(event.pointerId); setDragging(true); }}
          onKeyDown={(event) => {
            if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
              event.preventDefault();
              setSplitPercent((value) => clampSplitPercent(value + (event.key === "ArrowLeft" ? -2 : 2)));
            }
          }}
        ><span /></div>

        <section className={`markdown-pane${isDirty ? " is-dirty" : ""}`} aria-label="Markdown output">
          <div className="pane-heading markdown-toolbar">
            <div className="markdown-title">
              <span>Markdown</span>
              {isDirty && <small className="unsaved-label">Unsaved changes</small>}
              {!isDirty && saveState === "saved" && <small className="saved-label">Saved</small>}
              {saveState === "error" && <small className="save-error" title={saveError ?? undefined}>Save failed</small>}
            </div>
            <div className="markdown-toolbar-actions">
              <button
                type="button"
                className="save-button"
                onClick={() => { void saveMarkdown(); }}
                disabled={!isDirty || saveState === "saving"}
                title="Save Markdown (Ctrl+S)"
              >
                {saveState === "saving" ? "Saving…" : "Save"}
              </button>
              <div className="view-toggle" role="tablist" aria-label="Markdown display mode">
                <button role="tab" aria-selected={viewMode === "source"} className={viewMode === "source" ? "active" : ""} onClick={() => setViewMode("source")}>Source</button>
                <button role="tab" aria-selected={viewMode === "preview"} className={viewMode === "preview" ? "active" : ""} onClick={() => setViewMode("preview")}>Preview</button>
              </div>
            </div>
          </div>
          {viewMode === "source" ? (
            <Suspense fallback={<div className="editor-loading">Loading Markdown editor…</div>}>
              <MarkdownEditor
                value={draftMarkdown}
                theme={theme}
                onChange={(value) => {
                  setDraftMarkdown(value);
                  setSaveState("idle");
                  setSaveError(null);
                }}
                onSave={() => { void saveMarkdown(); }}
              />
            </Suspense>
          ) : (
            <article className="markdown-preview">
              <Markdown
                remarkPlugins={[remarkGfm]}
                components={{
                  img: ({ src, alt }) => <MarkdownImage filePath={file.path} src={src} alt={alt} />,
                  a: ({ children, href }) => <span className="preview-link" title={href}>{children}</span>,
                }}
              >{draftMarkdown}</Markdown>
            </article>
          )}
        </section>
      </div>
    </main>
  );
}
