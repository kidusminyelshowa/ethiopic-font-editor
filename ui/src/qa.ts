// The font check: every problem before release, grouped by kind. Clicking
// an item opens its glyph.

import type { QaItem, QaReport, QaTarget } from "./api";
import { el } from "./dom";

export const CATEGORY_NAMES: Record<string, string> = {
  outline: "Outlines",
  coverage: "Coverage",
  codepoint: "Code points",
  width: "Widths",
  naming: "Names",
  metrics: "Line spacing",
  features: "Features",
  masters: "Masters",
};

/** Items grouped by category, keeping the report's order (errors first). */
export function groupItems(items: QaItem[]): [string, QaItem[]][] {
  const groups = new Map<string, QaItem[]>();
  for (const i of items) {
    const g = groups.get(i.category) ?? [];
    g.push(i);
    groups.set(i.category, g);
  }
  return [...groups];
}

export function summary(r: QaReport): string {
  if (!r.items.length) return "No problems found.";
  const parts = [];
  if (r.errors) parts.push(`${r.errors} error${r.errors === 1 ? "" : "s"}`);
  if (r.warnings) parts.push(`${r.warnings} warning${r.warnings === 1 ? "" : "s"}`);
  const notes = r.items.length - r.errors - r.warnings;
  if (notes) parts.push(`${notes} note${notes === 1 ? "" : "s"}`);
  return parts.join(" · ");
}

export function showQaReport(report: QaReport, open: (t: QaTarget) => void, recheck: () => void): void {
  document.querySelector(".qa-dialog")?.remove();
  const close = () => dialog.remove();
  const list = el("div", { class: "shortcuts-list qa-list" });
  for (const [cat, items] of groupItems(report.items)) {
    list.append(el("div", { class: "menu-label" }, CATEGORY_NAMES[cat] ?? cat));
    for (const i of items) {
      const row = el(
        "button",
        { class: `qa-item ${i.severity}`, ...(i.target ? {} : { disabled: "" }) },
        el("span", { class: "qa-dot", "aria-label": i.severity }),
        el("span", { class: "qa-msg" }, i.message),
      );
      if (i.target) {
        const t = i.target;
        row.addEventListener("click", () => {
          close();
          open(t);
        });
      }
      list.append(row);
    }
  }
  const again = el("button", { class: "pill small ghost" }, "Check again");
  again.addEventListener("click", () => {
    close();
    recheck();
  });
  const done = el("button", { class: "pill small" }, "Done");
  done.addEventListener("click", close);
  const dialog = el(
    "div",
    { class: "shortcuts-dialog qa-dialog", role: "dialog", "aria-label": "Font check" },
    el(
      "div",
      { class: "shortcuts-panel" },
      el("h2", { class: "shortcuts-title" }, "Font check"),
      el("p", { class: "shortcuts-note" }, summary(report)),
      list,
      el("div", { class: "shortcuts-foot" }, again, done),
    ),
  );
  dialog.addEventListener("click", (e) => {
    if (e.target === dialog) close();
  });
  const onKey = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      close();
      window.removeEventListener("keydown", onKey);
    }
  };
  window.addEventListener("keydown", onKey);
  document.body.append(dialog);
}
