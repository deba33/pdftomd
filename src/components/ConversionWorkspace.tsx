import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import Markdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { FileInfo, MarkdownViewMode } from "../types";
import { clampSplitPercent, imageMimeType, normalizeMarkdownAssetPath } from "../workspace";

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
  onChooseAnother: () => void;
  onBackToOptions: () => void;
}

export function ConversionWorkspace({ file, pdfUrl, markdown, outputPath, onChooseAnother, onBackToOptions }: ConversionWorkspaceProps) {
  const [viewMode, setViewMode] = useState<MarkdownViewMode>("preview");
  const [splitPercent, setSplitPercent] = useState(50);
  const [dragging, setDragging] = useState(false);
  const splitRef = useRef<HTMLDivElement>(null);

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
          <button className="secondary-button" onClick={onBackToOptions}>Options</button>
          <button className="primary-button small" onClick={onChooseAnother}>New PDF</button>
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

        <section className="markdown-pane" aria-label="Markdown output">
          <div className="pane-heading markdown-toolbar">
            <span>Markdown</span>
            <div className="view-toggle" role="tablist" aria-label="Markdown display mode">
              <button role="tab" aria-selected={viewMode === "source"} className={viewMode === "source" ? "active" : ""} onClick={() => setViewMode("source")}>Source</button>
              <button role="tab" aria-selected={viewMode === "preview"} className={viewMode === "preview" ? "active" : ""} onClick={() => setViewMode("preview")}>Preview</button>
            </div>
          </div>
          {viewMode === "source" ? (
            <pre className="markdown-source"><code>{markdown}</code></pre>
          ) : (
            <article className="markdown-preview">
              <Markdown
                remarkPlugins={[remarkGfm]}
                components={{
                  img: ({ src, alt }) => <MarkdownImage filePath={file.path} src={src} alt={alt} />,
                  a: ({ children, href }) => <span className="preview-link" title={href}>{children}</span>,
                }}
              >{markdown}</Markdown>
            </article>
          )}
        </section>
      </div>
    </main>
  );
}
