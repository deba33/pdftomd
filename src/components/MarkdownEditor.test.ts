import { describe, expect, it } from "vitest";
import { monacoTheme } from "../editor";

describe("monacoTheme", () => {
  it("uses Monaco's light theme for the light app theme", () => {
    expect(monacoTheme("light")).toBe("vs");
  });

  it("uses Monaco's dark theme for the dark app theme", () => {
    expect(monacoTheme("dark")).toBe("vs-dark");
  });
});
