// Font info sections of the font properties panel: names in other
// languages, legal and vendor names, classification and line spacing.

import type { FontInfo, FontProperties, VerticalOverrides } from "./api";
import { el } from "./dom";

export const LANGUAGES: [string, string][] = [
  ["am", "Amharic family name"],
  ["ti", "Tigrinya family name"],
  ["om", "Oromo family name"],
];

export const WEIGHTS: [number, string][] = [
  [100, "Thin"],
  [200, "ExtraLight"],
  [300, "Light"],
  [400, "Regular"],
  [500, "Medium"],
  [600, "SemiBold"],
  [700, "Bold"],
  [800, "ExtraBold"],
  [900, "Black"],
];

export const WIDTHS = ["UltraCondensed", "ExtraCondensed", "Condensed", "SemiCondensed", "Normal", "SemiExpanded", "Expanded", "ExtraExpanded", "UltraExpanded"];

const EMBEDDING: [NonNullable<FontInfo["embedding"]>, string][] = [
  ["installable", "Installable"],
  ["editable", "Editable"],
  ["previewPrint", "Preview & print"],
  ["restricted", "Restricted"],
];

/** A number that may be left empty for the computed value. */
export function parseOptional(value: string): number | null {
  const t = value.trim();
  if (t === "") return null;
  const v = Number(t);
  return Number.isFinite(v) ? v : null;
}

/** Text when a glyph sticks out past the Windows ascent or descent. */
export function clippingNote(p: Pick<FontProperties, "clipped">): string | null {
  if (!p.clipped.length) return null;
  const chars = [...new Set(p.clipped.map((c) => c.ch))];
  const shown = chars.slice(0, 8).join(" ");
  return `Windows clips ${chars.length} glyph${chars.length === 1 ? "" : "s"}: ${shown}${chars.length > 8 ? " …" : ""}`;
}

export function fontInfoSections(info: FontInfo, p: FontProperties, save: () => void): HTMLElement[] {
  const field = (label: string, input: HTMLElement, title?: string) =>
    el("label", { class: "field", ...(title ? { title } : {}) }, el("span", {}, label), input);
  const text = (label: string, key: keyof FontInfo, placeholder = "", title?: string) => {
    const input = el("input", { type: "text", value: String(info[key] ?? ""), placeholder, spellcheck: "false" }) as HTMLInputElement;
    input.addEventListener("change", () => {
      (info as unknown as Record<string, unknown>)[key] = input.value.trim();
      save();
    });
    return field(label, input, title);
  };
  const select = <T extends string | number>(label: string, options: [T, string][], value: T, set: (v: T) => void) => {
    const s = el("select", {}) as HTMLSelectElement;
    for (const [v, name] of options) s.append(el("option", { value: String(v) }, name));
    s.value = String(value);
    s.addEventListener("change", () => {
      const found = options.find(([v]) => String(v) === s.value);
      if (found) {
        set(found[0]);
        save();
      }
    });
    return field(label, s);
  };

  const localized = { ...(info.localized_family ?? {}) };
  info.localized_family = localized;
  const names = LANGUAGES.map(([tag, label]) => {
    const input = el("input", { type: "text", value: localized[tag] ?? "", spellcheck: "false" }) as HTMLInputElement;
    input.addEventListener("change", () => {
      const v = input.value.trim();
      if (v) localized[tag] = v;
      else delete localized[tag];
      save();
    });
    return field(label, input);
  });

  const vertical: VerticalOverrides = { ...(info.vertical ?? {}) };
  info.vertical = vertical;
  const vm = p.vertical;
  const metric = (label: string, key: keyof VerticalOverrides, computed: number, title: string) => {
    const v = vertical[key];
    const input = el("input", { type: "number", value: v == null ? "" : String(v), placeholder: String(computed), step: "1" }) as HTMLInputElement;
    input.addEventListener("change", () => {
      vertical[key] = parseOptional(input.value);
      save();
    });
    return field(label, input, title);
  };
  const note = clippingNote(p);
  const weightOptions: [number, string][] = [[0, "From style name"], ...WEIGHTS.map(([w, n]) => [w, `${w} ${n}`] as [number, string])];

  return [
    el("h3", { class: "section-label" }, "Names"),
    ...names,
    el("h3", { class: "section-label" }, "Legal"),
    text("Copyright", "copyright", "Copyright 2026 …"),
    text("Trademark", "trademark"),
    el("div", { class: "field-row" }, text("License", "license", "SIL Open Font License 1.1"), text("License URL", "license_url", "https://openfontlicense.org")),
    text("Description", "description"),
    el("h3", { class: "section-label" }, "Vendor"),
    el("div", { class: "field-row" }, text("Vendor ID", "vendor_id", "NONE", "Four letters registered with Microsoft"), text("Manufacturer", "manufacturer")),
    el("div", { class: "field-row" }, text("Vendor URL", "vendor_url"), text("Designer URL", "designer_url")),
    el("h3", { class: "section-label" }, "Classification"),
    el(
      "div",
      { class: "field-row" },
      select("Weight", weightOptions, info.weight_class ?? 0, (v) => (info.weight_class = v || null)),
      select("Width", WIDTHS.map((n, i) => [i + 1, n] as [number, string]), info.width_class ?? 5, (v) => (info.width_class = v === 5 ? null : v)),
    ),
    select("Embedding", EMBEDDING, info.embedding ?? "installable", (v) => (info.embedding = v)),
    el("h3", { class: "section-label" }, "Line spacing"),
    el(
      "div",
      { class: "field-row" },
      metric("Ascender", "ascender", vm.ascender, "Typographic ascender; empty fits the tallest glyph"),
      metric("Descender", "descender", Math.abs(vm.descender), "Typographic descender, below the baseline"),
      metric("Line gap", "line_gap", vm.lineGap, "Extra space between lines"),
    ),
    el(
      "div",
      { class: "field-row" },
      metric("Win ascent", "win_ascent", vm.winAscent, "Windows cuts off ink above this"),
      metric("Win descent", "win_descent", vm.winDescent, "Windows cuts off ink below this"),
    ),
    el("p", { class: "subtle" }, `Line height ${vm.ascender - vm.descender + vm.lineGap} · ink ${vm.yMin} to ${vm.yMax}, in every master`),
    ...(note ? [el("p", { class: "subtle error-note" }, note)] : []),
  ];
}
