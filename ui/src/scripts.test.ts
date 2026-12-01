import { describe, expect, it } from "vitest";
import { summary } from "./scripts";

describe("script runs", () => {
  it("sums up a run in one line", () => {
    expect(summary({ output: "", ok: true, timedOut: false, changed: true })).toBe("Done. The font changed.");
    expect(summary({ output: "Traceback\nValueError: nope\n", ok: false, timedOut: false, changed: false })).toBe("ValueError: nope");
    expect(summary({ output: "", ok: false, timedOut: true, changed: false })).toMatch(/too long/);
  });
});
