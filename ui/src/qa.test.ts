import { describe, expect, it } from "vitest";
import { groupItems, summary } from "./qa";

describe("font check", () => {
  it("groups items and counts them", () => {
    const items = [
      { severity: "error" as const, category: "outline", message: "a" },
      { severity: "warning" as const, category: "metrics", message: "b" },
      { severity: "info" as const, category: "outline", message: "c" },
    ];
    expect(groupItems(items).map(([c, i]) => [c, i.length])).toEqual([["outline", 2], ["metrics", 1]]);
    expect(summary({ items, errors: 1, warnings: 1 })).toBe("1 error · 1 warning · 1 note");
    expect(summary({ items: [], errors: 0, warnings: 0 })).toBe("No problems found.");
  });
});
