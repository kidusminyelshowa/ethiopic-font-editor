import { describe, expect, it } from "vitest";
import { cost, parseTarget, sheetGrid, spacingSample } from "./ai";

describe("AI assistance helpers", () => {
  it("prices a request", () => {
    expect(cost({ inputTokens: 100_000, outputTokens: 5_000, costUsd: 0.5 })).toBe("$0.50");
    expect(cost({ inputTokens: 100, outputTokens: 10, costUsd: 0.0006 })).toBe("under 1¢");
    expect(cost({ inputTokens: 100, outputTokens: 10, costUsd: 0 })).toBe("free");
  });
  it("reads targets", () => {
    expect(parseTarget("base:ha")).toEqual({ kind: "base", id: "ha" });
    expect(parseTarget("symbol:uni1361")).toEqual({ kind: "symbol", id: "uni1361" });
    expect(parseTarget("fidel:x")).toBeNull();
  });
  it("lays out the sheet", () => {
    expect(sheetGrid(45)).toEqual({ columns: 20, rows: 3 });
    expect(sheetGrid(3)).toEqual({ columns: 3, rows: 1 });
  });
  it("builds spacing lines from letters only", () => {
    const lines = spacingSample(["ሀ", "ለ", "።"]);
    expect(lines[0]).toBe("ሀለ");
    expect(lines[1]).toBe("ሀሀሀ ሀለሀ");
  });
});
