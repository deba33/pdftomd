import { ConsoleMessage } from "../types";

interface ConsoleLogProps {
  visible: boolean;
  messages: ConsoleMessage[];
  onToggle: (visible: boolean) => void;
}

export function ConsoleLog({ visible, messages, onToggle }: ConsoleLogProps) {
  return (
    <div className="console-log">
      <div className="console-toggle">
        <label>
          <input
            type="checkbox"
            checked={visible}
            onChange={(e) => onToggle(e.target.checked)}
          />
          Show Console Log
        </label>
      </div>
      {visible && (
        <div className="console-output" role="log" aria-live="polite">
          {messages.map((msg, idx) => (
            <div key={idx} className={`console-message console-${msg.level}`}>
              <span className="console-level">[{msg.level.toUpperCase()}]</span>{" "}
              <span className="console-text">{msg.message}</span>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
