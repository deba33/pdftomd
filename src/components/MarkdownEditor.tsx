import { useEffect, useRef } from "react";
import * as monaco from "monaco-editor/editor";
import EditorWorker from "monaco-editor/editor/editor.worker?worker";
import "monaco-editor/features/bracketMatching/register";
import "monaco-editor/features/clipboard/register";
import "monaco-editor/features/codeEditor/register";
import "monaco-editor/features/find/register";
import "monaco-editor/features/lineSelection/register";
import "monaco-editor/features/multicursor/register";
import "monaco-editor/features/wordOperations/register";
import "monaco-editor/languages/definitions/markdown/register";
import { AppTheme } from "../theme";
import { monacoTheme } from "../editor";

interface MonacoEnvironment {
  getWorker: () => Worker;
}

const monacoGlobal = globalThis as typeof globalThis & {
  MonacoEnvironment?: MonacoEnvironment;
};

monacoGlobal.MonacoEnvironment = {
  getWorker: () => new EditorWorker(),
};

interface MarkdownEditorProps {
  value: string;
  theme: AppTheme;
  onChange: (value: string) => void;
  onSave: () => void;
}

export function MarkdownEditor({ value, theme, onChange, onSave }: MarkdownEditorProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const modelRef = useRef<monaco.editor.ITextModel | null>(null);
  const onChangeRef = useRef(onChange);
  const onSaveRef = useRef(onSave);

  useEffect(() => {
    onChangeRef.current = onChange;
  }, [onChange]);

  useEffect(() => {
    onSaveRef.current = onSave;
  }, [onSave]);

  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;

    const model = monaco.editor.createModel(value, "markdown");
    const editor = monaco.editor.create(container, {
      model,
      theme: monacoTheme(theme),
      ariaLabel: "Markdown source editor",
      automaticLayout: true,
      fontFamily: '"Cascadia Code", Consolas, monospace',
      fontSize: 12,
      lineHeight: 20,
      lineNumbersMinChars: 3,
      minimap: { enabled: false },
      overviewRulerLanes: 0,
      padding: { top: 14, bottom: 14 },
      renderLineHighlight: "line",
      scrollBeyondLastLine: false,
      stickyScroll: { enabled: false },
      tabSize: 2,
      wordWrap: "on",
      wrappingIndent: "same",
    });

    modelRef.current = model;
    const changeSubscription = model.onDidChangeContent(() => {
      onChangeRef.current(model.getValue());
    });
    editor.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyS, () => {
      onSaveRef.current();
    });

    return () => {
      changeSubscription.dispose();
      editor.dispose();
      model.dispose();
      modelRef.current = null;
    };
  }, []);

  useEffect(() => {
    const model = modelRef.current;
    if (model && model.getValue() !== value) model.setValue(value);
  }, [value]);

  useEffect(() => {
    monaco.editor.setTheme(monacoTheme(theme));
  }, [theme]);

  return (
    <div
      ref={containerRef}
      className="markdown-source monaco-markdown-editor"
      aria-keyshortcuts="Control+F2 Control+Shift+L Control+S"
    />
  );
}
