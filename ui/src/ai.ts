// AI assistance: a Claude review of the whole font, and spacing and
// kerning proposals the designer picks from. Pictures are drawn here with
// the live proof font and sent with the glyph table.

import type { AiDraft, AiGlyph, AiProposals, AiProvider, AiReview, AiStatus, AiUsage, DrawingTarget } from "./api";
import { el } from "./dom";

/** What a run cost, as the provider reported it. */
export function cost(u: AiUsage): string {
  const d = u.costUsd ?? 0;
  if (d <= 0) return "free";
  return d < 0.01 ? "under 1¢" : `$${d.toFixed(2)}`;
}

/** "base:ha" → { kind: "base", id: "ha" }. */
export function parseTarget(t: string): DrawingTarget | null {
  const i = t.indexOf(":");
  if (i < 0) return null;
  const kind = t.slice(0, i);
  if (kind !== "base" && kind !== "symbol") return null;
  return { kind, id: t.slice(i + 1) } as DrawingTarget;
}

/** Cell layout for the review sheet: columns and rows for n glyphs. */
export function sheetGrid(n: number, maxColumns = 20): { columns: number; rows: number } {
  const columns = Math.max(1, Math.min(maxColumns, n));
  return { columns, rows: Math.ceil(n / columns) };
}

function png(canvas: HTMLCanvasElement): string {
  return canvas.toDataURL("image/png").split(",")[1] ?? "";
}

/** A labelled sheet of glyphs in the proof font, as base64 PNG. */
export function renderSheet(family: string, glyphs: string[]): string {
  const cell = 84;
  const { columns, rows } = sheetGrid(glyphs.length);
  const c = document.createElement("canvas");
  c.width = columns * cell;
  c.height = rows * cell;
  const g = c.getContext("2d")!;
  g.fillStyle = "#fff";
  g.fillRect(0, 0, c.width, c.height);
  g.strokeStyle = "#ddd";
  glyphs.forEach((ch, i) => {
    const x = (i % columns) * cell;
    const y = Math.floor(i / columns) * cell;
    g.strokeRect(x + 0.5, y + 0.5, cell - 1, cell - 1);
    g.fillStyle = "#999";
    g.font = "11px sans-serif";
    g.fillText(ch, x + 4, y + 13);
    g.fillStyle = "#000";
    g.font = `52px "${family}"`;
    g.textAlign = "center";
    g.fillText(ch, x + cell / 2, y + cell - 18);
    g.textAlign = "start";
  });
  return png(c);
}

/** Lines of text in the proof font, as base64 PNG. */
export function renderProof(family: string, lines: string[]): string {
  const size = 44;
  const c = document.createElement("canvas");
  const g = c.getContext("2d")!;
  g.font = `${size}px "${family}"`;
  const width = Math.min(2000, Math.max(...lines.map((l) => g.measureText(l).width)) + 40);
  c.width = Math.ceil(width);
  c.height = lines.length * size * 1.6 + 20;
  g.fillStyle = "#fff";
  g.fillRect(0, 0, c.width, c.height);
  g.fillStyle = "#000";
  g.font = `${size}px "${family}"`;
  lines.forEach((l, i) => g.fillText(l, 20, (i + 1) * size * 1.6));
  return png(c);
}

/** Sample lines that pair every drawn letter with a few others. */
export function spacingSample(glyphs: string[]): string[] {
  const letters = glyphs.filter((ch) => /\p{L}/u.test(ch));
  const lines: string[] = [];
  for (let i = 0; i < letters.length; i += 12) lines.push(letters.slice(i, i + 12).join(""));
  if (letters.length >= 2) {
    const ctrl = letters[0];
    lines.push(letters.slice(0, 24).map((ch) => `${ctrl}${ch}${ctrl}`).join(" "));
  }
  return lines.slice(0, 14);
}

export interface AiHost {
  status: () => Promise<AiStatus>;
  setKey: (provider: AiProvider, key: string) => Promise<void>;
  setSettings: (provider: AiProvider, model: string) => Promise<void>;
  glyphs: () => Promise<AiGlyph[]>;
  family: () => string | null;
  review: (sheet: string) => Promise<AiReview>;
  spacing: (proof: string, sample: string) => Promise<AiProposals>;
  draft: (target: string, ch: string, reference: string) => Promise<AiDraft>;
  draftChoice: () => { target: string; ch: string } | null;
  useDraft: (target: string, contours: AiDraft["contours"], advance: number, asBackground: boolean) => Promise<void>;
  open: (ch: string) => void;
  applySpacing: (target: DrawingTarget, lsb: number, rsb: number) => Promise<void>;
  applyKern: (left: string, right: string, value: number) => Promise<void>;
  afterApply: () => void;
  toast: (msg: string, kind?: "error") => void;
}

function dialog(title: string, body: HTMLElement[], foot: HTMLElement[]) {
  document.querySelector(".ai-dialog")?.remove();
  const d = el(
    "div",
    { class: "shortcuts-dialog ai-dialog", role: "dialog", "aria-label": title },
    el("div", { class: "shortcuts-panel ai-panel" }, el("h2", { class: "shortcuts-title" }, title), ...body, el("div", { class: "shortcuts-foot" }, ...foot)),
  );
  d.addEventListener("click", (e) => {
    if (e.target === d) d.remove();
  });
  document.body.append(d);
  return d;
}

const PROVIDERS: [AiProvider, string, string][] = [
  ["anthropic", "Claude (Anthropic)", "Anthropic API key"],
  ["openrouter", "OpenRouter", "OpenRouter API key"],
];

/** Provider, model and API key, kept on this computer. */
export async function showAiSettings(host: AiHost, then?: () => void) {
  const st = await host.status();
  let provider: AiProvider = st.provider;
  const pick = el("select", {}) as HTMLSelectElement;
  for (const [id, name] of PROVIDERS) pick.append(el("option", { value: id }, name));
  pick.value = provider;
  const model = el("input", { type: "text", value: st.provider === "openrouter" ? st.model : "", placeholder: st.defaultOpenrouterModel, spellcheck: "false" }) as HTMLInputElement;
  const modelField = el("label", { class: "field" }, el("span", {}, "Model"), model);
  const keyLabel = el("span", {}, "");
  const input = el("input", { type: "password", spellcheck: "false", autocomplete: "off" }) as HTMLInputElement;
  const note = el("p", { class: "shortcuts-note" }, "");
  const show = () => {
    const isOpen = provider === "openrouter";
    modelField.hidden = !isOpen;
    keyLabel.textContent = PROVIDERS.find(([id]) => id === provider)![2];
    const same = provider === st.provider;
    input.placeholder = same && st.hasKey ? "Saved. Paste a new key to replace it" : isOpen ? "sk-or-…" : "sk-ant-…";
    note.textContent = isOpen
      ? "OpenRouter runs many models, including free ones. Free models have daily limits, and some providers may keep what you send. Pick a model that accepts images."
      : same && st.fromEnv
        ? "Using the key in ANTHROPIC_API_KEY."
        : "Claude Opus 5.5. Each review or proposal costs a few cents, shown after it runs.";
  };
  pick.addEventListener("change", () => {
    provider = pick.value as AiProvider;
    show();
  });
  show();
  const save = el("button", { class: "pill small" }, "Save");
  const forget = el("button", { class: "pill small ghost" }, "Remove key");
  forget.hidden = !st.hasKey || st.fromEnv;
  const box = dialog(
    "AI assistance",
    [
      note,
      el(
        "div",
        { class: "ai-body" },
        el("label", { class: "field" }, el("span", {}, "Provider"), pick),
        modelField,
        el("label", { class: "field" }, keyLabel, input),
        el("p", { class: "subtle" }, "Keys stay on this computer."),
      ),
    ],
    [forget, el("span", { class: "grow" }), save],
  );
  save.addEventListener("click", async () => {
    try {
      await host.setSettings(provider, provider === "openrouter" ? model.value.trim() : "");
      if (input.value.trim()) await host.setKey(provider, input.value.trim());
      box.remove();
      then?.();
    } catch (e) {
      host.toast(String(e), "error");
    }
  });
  forget.addEventListener("click", async () => {
    await host.setKey(provider, "");
    box.remove();
    host.toast("Removed the API key.");
  });
  input.focus();
}

async function ready(host: AiHost, next: () => void): Promise<string | null> {
  const st = await host.status();
  if (!st.hasKey) {
    void showAiSettings(host, next);
    return null;
  }
  const family = host.family();
  if (!family) {
    host.toast("Draw some glyphs first.", "error");
    return null;
  }
  return family;
}

function busy(title: string, what: string) {
  return dialog(title, [el("p", { class: "shortcuts-note ai-busy" }, what)], []);
}

/** Claude looks over the whole font and notes what to fix. */
export async function runReview(host: AiHost) {
  const family = await ready(host, () => void runReview(host));
  if (!family) return;
  const glyphs = (await host.glyphs()).map((g) => g.ch).slice(0, 400);
  if (!glyphs.length) return host.toast("Draw some glyphs first.", "error");
  await document.fonts.load(`52px "${family}"`);
  const wait = busy("AI review", `Looking at ${glyphs.length} glyphs. This takes up to a minute.`);
  try {
    const r = await host.review(renderSheet(family, glyphs));
    wait.remove();
    const list = el("div", { class: "shortcuts-list qa-list" });
    for (const i of r.items) {
      const row = el(
        "button",
        { class: `qa-item ${i.severity}`, title: "Open this glyph" },
        el("span", { class: "qa-dot", "aria-label": i.severity }),
        el("span", { class: "qa-msg" }, el("strong", {}, `${i.ch} `), i.message, i.suggestion ? el("span", { class: "subtle" }, ` ${i.suggestion}`) : ""),
      );
      row.addEventListener("click", () => {
        document.querySelector(".ai-dialog")?.remove();
        host.open(i.ch);
      });
      list.append(row);
    }
    const done = el("button", { class: "pill small" }, "Done");
    const d = dialog("AI review", [el("p", { class: "shortcuts-note" }, r.summary), list, el("p", { class: "shortcuts-note subtle" }, `Cost: ${cost(r.usage)}`)], [el("span", { class: "grow" }), done]);
    done.addEventListener("click", () => d.remove());
  } catch (e) {
    wait.remove();
    host.toast(String(e), "error");
  }
}

/** Claude proposes sidebearings and kerning; the designer ticks what to keep. */
export async function runSpacing(host: AiHost) {
  const family = await ready(host, () => void runSpacing(host));
  if (!family) return;
  const glyphs = (await host.glyphs()).map((g) => g.ch);
  const lines = spacingSample(glyphs);
  if (!lines.length) return host.toast("Draw some letters first.", "error");
  await document.fonts.load(`44px "${family}"`);
  const wait = busy("AI spacing", "Reading the spacing. This takes up to a minute.");
  try {
    const r = await host.spacing(renderProof(family, lines), lines.join("\n"));
    wait.remove();
    const picks: { on: boolean; apply: () => Promise<void> }[] = [];
    const list = el("div", { class: "shortcuts-list ai-proposals" });
    const row = (label: string, reason: string, apply: () => Promise<void>) => {
      const box = el("input", { type: "checkbox", checked: "" }) as HTMLInputElement;
      const pick = { on: true, apply };
      box.addEventListener("change", () => (pick.on = box.checked));
      picks.push(pick);
      list.append(el("label", { class: "ai-proposal" }, box, el("span", { class: "ai-what" }, label), el("span", { class: "subtle" }, reason)));
    };
    if (r.spacing.length) list.append(el("div", { class: "menu-label" }, "Sidebearings"));
    for (const s of r.spacing) {
      const t = parseTarget(s.target);
      if (t) row(`${s.ch}  ${s.lsb} | ${s.rsb}`, s.reason, () => host.applySpacing(t, s.lsb, s.rsb));
    }
    if (r.kerning.length) list.append(el("div", { class: "menu-label" }, "Kerning"));
    for (const k of r.kerning) row(`${k.left}${k.right}  ${k.value > 0 ? "+" : ""}${k.value}`, k.reason, () => host.applyKern(k.left, k.right, k.value));
    const apply = el("button", { class: "pill small" }, "Apply chosen");
    const cancel = el("button", { class: "pill small ghost" }, "Discard");
    const d = dialog("AI spacing", [el("p", { class: "shortcuts-note" }, r.summary || "No changes proposed."), list, el("p", { class: "shortcuts-note subtle" }, `Cost: ${cost(r.usage)}`)], [cancel, el("span", { class: "grow" }), apply]);
    apply.disabled = !picks.length;
    cancel.addEventListener("click", () => d.remove());
    apply.addEventListener("click", async () => {
      let n = 0;
      try {
        for (const p of picks.filter((p) => p.on)) {
          await p.apply();
          n++;
        }
        d.remove();
        host.toast(`Applied ${n} ${n === 1 ? "change" : "changes"}. Undo them in the glyphs' metric keys or the kerning view.`);
      } catch (e) {
        host.toast(String(e), "error");
      }
      host.afterApply();
    });
  } catch (e) {
    wait.remove();
    host.toast(String(e), "error");
  }
}

/** The character in the system's Ethiopic font, as base64 PNG: what to draw, not how. */
export function renderReference(ch: string): string {
  const c = document.createElement("canvas");
  c.width = c.height = 384;
  const g = c.getContext("2d")!;
  g.fillStyle = "#fff";
  g.fillRect(0, 0, c.width, c.height);
  g.fillStyle = "#000";
  const fonts = getComputedStyle(document.documentElement).getPropertyValue("--ethiopic").trim() || `"Noto Sans Ethiopic", "Nyala", "Kefa", serif`;
  g.font = `300px ${fonts}`;
  g.textAlign = "center";
  g.fillText(ch, c.width / 2, 300);
  return png(c);
}

/** A y-up outline as an SVG preview with the baseline and advance shown. */
export function draftPreview(d: AiDraft, upm: number): SVGSVGElement {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  const top = upm * 0.8;
  const w = Math.max(d.advance, upm * 0.5);
  svg.setAttribute("viewBox", `-40 ${-top - 40} ${w + 80} ${upm + 80}`);
  svg.setAttribute("class", "ai-draft-preview");
  const box = document.createElementNS(ns, "rect");
  box.setAttribute("x", "0");
  box.setAttribute("y", String(-top));
  box.setAttribute("width", String(d.advance));
  box.setAttribute("height", String(upm));
  box.setAttribute("class", "ai-draft-box");
  const path = document.createElementNS(ns, "path");
  path.setAttribute("d", d.preview);
  path.setAttribute("transform", "scale(1,-1)");
  svg.append(box, path);
  return svg;
}

/** AI drafts the open or selected letter or symbol; the designer keeps it as the drawing or a background. */
export async function runDraft(host: AiHost) {
  const pick = host.draftChoice();
  if (!pick) return host.toast("Open or select a letter or symbol to draft.", "error");
  const st = await host.status();
  if (!st.hasKey) return void showAiSettings(host, () => void runDraft(host));
  const drawn = (await host.glyphs()).some((g) => g.target === pick.target);
  const wait = busy("AI draft", `Drafting ${pick.ch} in the style of your drawn glyphs. This takes up to a minute.`);
  try {
    const d = await host.draft(pick.target, pick.ch, renderReference(pick.ch));
    wait.remove();
    const asDrawing = el("button", { class: "pill small", title: drawn ? "This glyph is drawn already; keep the draft as a background to trace" : "Put the draft in as the drawing, to edit" }, "Use as drawing");
    (asDrawing as HTMLButtonElement).disabled = drawn;
    const asBack = el("button", { class: "pill small ghost", title: "Show the draft behind the drawing, to trace over" }, "Use as background");
    const discard = el("button", { class: "pill small ghost" }, "Discard");
    const box = dialog(
      `AI draft of ${pick.ch}`,
      [el("div", { class: "ai-draft" }, draftPreview(d, d.upm)), el("p", { class: "shortcuts-note" }, d.notes), el("p", { class: "shortcuts-note subtle" }, `Width ${d.advance}. Cost: ${cost(d.usage)}`)],
      [discard, el("span", { class: "grow" }), asBack, asDrawing],
    );
    const use = async (bg: boolean) => {
      try {
        await host.useDraft(d.target, d.contours, d.advance, bg);
        box.remove();
        host.toast(bg ? "Draft is in the background" : "Draft is in. Edit away.");
        host.afterApply();
      } catch (e) {
        host.toast(String(e), "error");
      }
    };
    asDrawing.addEventListener("click", () => void use(false));
    asBack.addEventListener("click", () => void use(true));
    discard.addEventListener("click", () => box.remove());
  } catch (e) {
    wait.remove();
    host.toast(String(e), "error");
  }
}
