import { describe, expect, it } from "vitest";
import { clippingNote, parseOptional } from "./fontInfo";

describe("font info", () => {
  it("leaves empty numbers to the computed value", () => {
    expect(parseOptional("")).toBeNull();
    expect(parseOptional(" 900 ")).toBe(900);
    expect(parseOptional("x")).toBeNull();
  });
  it("names clipped glyphs once each", () => {
    expect(clippingNote({ clipped: [] })).toBeNull();
    const c = { ch: "ሀ", master: "Regular", yMax: 1200, yMin: 0 };
    expect(clippingNote({ clipped: [c, { ...c, master: "Bold" }] })).toBe("Windows clips 1 glyph: ሀ");
  });
});
