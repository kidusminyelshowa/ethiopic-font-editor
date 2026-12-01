import { describe, expect, it } from "vitest";
import { groupChanges, label, sortComments } from "./history";

describe("version history", () => {
  it("names what changed in plain words", () => {
    expect(label("base:ha")).toBe("Base ha");
    expect(label("fidel:ha/kaib")).toBe("Fidel ha kaib");
    expect(label("kerning")).toBe("Kerning");
  });

  it("groups drawings, fidel and settings", () => {
    const g = groupChanges([
      { what: "kerning", how: "changed" },
      { what: "fidel:ha/kaib", how: "changed" },
      { what: "base:la", how: "added" },
    ]);
    expect(g.map((x) => x.title)).toEqual(["Drawings", "Fidel states", "Settings"]);
    expect(groupChanges([])).toEqual([]);
  });

  it("lists open comments first, newest first, and hides resolved ones unless asked", () => {
    const all = {
      "base:ha": [
        { id: 1, author: "A", text: "old", created: "", resolved: true },
        { id: 3, author: "A", text: "new", created: "" },
      ],
      "symbol:uni1361": [{ id: 2, author: "B", text: "mid", created: "" }],
    };
    expect(sortComments(all, false).map((r) => r.c.id)).toEqual([3, 2]);
    expect(sortComments(all, true).map((r) => r.c.id)).toEqual([3, 2, 1]);
  });
});
