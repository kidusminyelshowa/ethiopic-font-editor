/**
 * History: named versions, branches, what changed since a version, and
 * comments on glyphs. Everything is kept in the .kid file.
 */

import type { Change, Comment, Comments, HistoryView, VersionOutlines } from "./api";
import { el } from "./dom";

export interface HistoryHost {
  history: () => Promise<HistoryView>;
  saveVersion: (name: string, note: string, created: string) => Promise<HistoryView>;
  restoreVersion: (id: number, created: string) => Promise<HistoryView>;
  startBranch: (name: string, from: number | null, created: string) => Promise<HistoryView>;
  switchBranch: (name: string, created: string) => Promise<HistoryView>;
  diff: (id: number) => Promise<Change[]>;
  outlines: (id: number, what: string) => Promise<VersionOutlines>;
  comments: () => Promise<Comments>;
  addComment: (on: string, author: string, text: string, created: string) => Promise<Comments>;
  resolveComment: (id: number, resolved: boolean) => Promise<Comments>;
  deleteComment: (id: number) => Promise<Comments>;
  /** Reload grid, editor and proof after the drawings were replaced. */
  reload: () => Promise<void>;
  /** Open what a key names: `base:ha`, `symbol:…`, `fidel:ha/kaib`. */
  open: (key: string) => void;
  toast: (msg: string, kind?: "error") => void;
}

const now = () => new Date().toISOString();

/** "2026-12-01T15:00:00Z" as local date and time, short. */
export function when(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString(undefined, { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" });
}

/** `fidel:ha/kaib` → "ha kaib"; `base:ha` → "Base ha". */
export function label(key: string): string {
  const [kind, id = ""] = key.split(/:(.*)/s);
  const names: Record<string, string> = { base: "Base", alteration: "Alteration", symbol: "Symbol", component: "Component", alternate: "Alternate", fidel: "Fidel" };
  const settings: Record<string, string> = { metrics: "Metrics and order rules", info: "Font info", kerning: "Kerning", features: "Features", spacing: "Spacing settings", design: "Masters and axes" };
  if (settings[key]) return settings[key];
  return `${names[kind] ?? kind} ${id.replace("/", " ")}`;
}

/** Changes grouped for the list: drawings, then fidel, then settings. */
export function groupChanges(changes: Change[]): { title: string; items: Change[] }[] {
  const drawing = changes.filter((c) => c.what.includes(":") && !c.what.startsWith("fidel:"));
  const fidel = changes.filter((c) => c.what.startsWith("fidel:"));
  const settings = changes.filter((c) => !c.what.includes(":"));
  return [
    { title: "Drawings", items: drawing },
    { title: "Fidel states", items: fidel },
    { title: "Settings", items: settings },
  ].filter((g) => g.items.length);
}

/** Open comments first, then newest first. */
export function sortComments(all: Comments, showResolved: boolean): { on: string; c: Comment }[] {
  const out: { on: string; c: Comment }[] = [];
  for (const [on, list] of Object.entries(all)) for (const c of list) if (showResolved || !c.resolved) out.push({ on, c });
  return out.sort((a, b) => Number(a.c.resolved) - Number(b.c.resolved) || b.c.id - a.c.id);
}

function dialog(title: string, body: HTMLElement[], foot: HTMLElement[]) {
  document.querySelector(".ver-dialog")?.remove();
  const d = el(
    "div",
    { class: "shortcuts-dialog ver-dialog", role: "dialog", "aria-label": title },
    el("div", { class: "shortcuts-panel ai-panel ver-panel" }, el("h2", { class: "shortcuts-title" }, title), ...body, el("div", { class: "shortcuts-foot" }, ...foot)),
  );
  d.addEventListener("click", (e) => {
    if (e.target === d) d.remove();
  });
  document.body.append(d);
  return d;
}

async function run<T>(host: HistoryHost, f: () => Promise<T>): Promise<T | null> {
  try {
    return await f();
  } catch (e) {
    host.toast(String(e), "error");
    return null;
  }
}

// ---------- Versions and branches ----------

export async function showHistory(host: HistoryHost) {
  const h = await run(host, host.history);
  if (h) renderHistory(host, h);
}

function renderHistory(host: HistoryHost, h: HistoryView) {
  const after = async (next: HistoryView | null, replaced: boolean, msg: string) => {
    if (!next) return;
    if (replaced) await host.reload();
    host.toast(msg);
    renderHistory(host, next);
  };

  // Branch picker.
  const branch = el("select", { title: "The branch new versions are saved on" }) as HTMLSelectElement;
  for (const b of h.branches) branch.append(el("option", { value: b }, b === "main" ? "Main" : b));
  branch.value = h.branch;
  branch.addEventListener("change", () => {
    const name = branch.value;
    void run(host, () => host.switchBranch(name, now())).then((v) => after(v, true, `On ${name === "main" ? "Main" : name}`));
  });
  const newBranch = el("button", { class: "pill small ghost", title: "Start a branch from the work as it is now" }, "New branch");
  newBranch.addEventListener("click", () => askBranch(host, null, after));

  // Save a version.
  const name = el("input", { type: "text", placeholder: "Version name, e.g. Contrast pass", spellcheck: "false" }) as HTMLInputElement;
  const note = el("input", { type: "text", placeholder: "Note (optional)" }) as HTMLInputElement;
  const save = el("button", { class: "pill small" }, "Save version");
  const doSave = () =>
    void run(host, () => host.saveVersion(name.value, note.value, now())).then((v) => after(v, false, `Saved “${name.value.trim()}”`));
  save.addEventListener("click", doSave);
  name.addEventListener("keydown", (e) => e.key === "Enter" && doSave());

  const list = el("div", { class: "ver-list" });
  if (!h.versions.length) list.append(el("p", { class: "side-note" }, "No versions yet. Save one to have a point to come back to."));
  for (const v of h.versions) {
    const compare = el("button", { class: "pill small ghost", title: "See what changed since this version" }, "Compare");
    const restore = el("button", { class: "pill small ghost", title: "Put this version's drawings back. Unsaved work is saved as a version first." }, "Restore");
    const fork = el("button", { class: "pill small ghost", title: "Start a branch from this version" }, "Branch");
    compare.addEventListener("click", () => void showDiff(host, v.id, v.name));
    restore.addEventListener("click", () => void run(host, () => host.restoreVersion(v.id, now())).then((n) => after(n, true, `Restored “${v.name}”`)));
    fork.addEventListener("click", () => askBranch(host, v.id, after));
    list.append(
      el(
        "div",
        { class: `ver-row${v.id === h.head ? " is-head" : ""}` },
        el(
          "div",
          { class: "ver-text" },
          el("strong", {}, v.name),
          v.id === h.head ? el("span", { class: "chip ver-chip" }, h.unsaved ? "Started from" : "Current") : "",
          v.branch !== "main" ? el("span", { class: "chip ver-chip branch" }, v.branch) : "",
          el("span", { class: "subtle" }, ` ${when(v.created)}`),
          v.note ? el("div", { class: "subtle" }, v.note) : "",
        ),
        el("div", { class: "ver-actions" }, compare, restore, fork),
      ),
    );
  }

  const done = el("button", { class: "pill small ghost" }, "Done");
  const d = dialog(
    "Version history",
    [
      el("div", { class: "ver-bar" }, el("span", { class: "subtle" }, "Branch"), branch, newBranch),
      el("div", { class: "ver-bar" }, name, note, save),
      ...(h.unsaved && h.head != null ? [el("p", { class: "shortcuts-note subtle" }, "There are changes since the current version.")] : []),
      list,
    ],
    [el("span", { class: "grow" }), done],
  );
  done.addEventListener("click", () => d.remove());
  name.focus();
}

function askBranch(host: HistoryHost, from: number | null, after: (v: HistoryView | null, replaced: boolean, msg: string) => Promise<void>) {
  const name = el("input", { type: "text", placeholder: "Branch name, e.g. Rounder terminals" }) as HTMLInputElement;
  const go = el("button", { class: "pill small" }, "Start branch");
  const back = el("button", { class: "pill small ghost" }, "Cancel");
  const d = dialog(
    "New branch",
    [el("p", { class: "shortcuts-note" }, from == null ? "From the work as it is now. Versions you save go on the new branch." : "From the chosen version. Unsaved work is saved as a version first."), el("div", { class: "ver-bar" }, name)],
    [back, el("span", { class: "grow" }), go],
  );
  const start = () => {
    const n = name.value;
    void run(host, () => host.startBranch(n, from, now())).then((v) => after(v, from != null, `On ${n.trim()}`));
  };
  go.addEventListener("click", start);
  name.addEventListener("keydown", (e) => e.key === "Enter" && start());
  back.addEventListener("click", () => {
    d.remove();
    void showHistory(host);
  });
  name.focus();
}

// ---------- What changed ----------

function overlay(o: VersionOutlines): SVGSVGElement {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  const w = Math.max(o.old?.advance ?? 0, o.new?.advance ?? 0, 600);
  svg.setAttribute("viewBox", `-60 -900 ${w + 120} 1200`);
  svg.setAttribute("class", "ver-overlay");
  for (const [shape, cls] of [
    [o.new, "now"],
    [o.old, "then"],
  ] as const) {
    if (!shape) continue;
    const p = document.createElementNS(ns, "path");
    p.setAttribute("d", shape.path);
    p.setAttribute("transform", "scale(1,-1)");
    p.setAttribute("class", cls);
    svg.append(p);
  }
  return svg;
}

async function showDiff(host: HistoryHost, id: number, name: string) {
  const changes = await run(host, () => host.diff(id));
  if (!changes) return;
  const view = el("div", { class: "ver-compare" }, el("p", { class: "side-note" }, "Pick a drawing to see it then and now."));
  const list = el("div", { class: "shortcuts-list ver-changes" });
  if (!changes.length) list.append(el("p", { class: "side-note" }, "Nothing has changed since this version."));
  for (const g of groupChanges(changes)) {
    list.append(el("h3", { class: "section-label" }, g.title));
    for (const c of g.items) {
      const row = el("button", { class: `qa-item ver-change ${c.how}` }, el("span", { class: "ver-how" }, c.how), label(c.what));
      const drawing = c.what.includes(":") && !c.what.startsWith("fidel:");
      row.addEventListener("click", async () => {
        if (!drawing) return host.open(c.what);
        const o = await run(host, () => host.outlines(id, c.what));
        if (!o) return;
        const open = el("button", { class: "pill small ghost" }, "Open");
        open.addEventListener("click", () => {
          document.querySelector(".ver-dialog")?.remove();
          host.open(c.what);
        });
        view.replaceChildren(
          overlay(o),
          el("div", { class: "ver-legend" }, el("span", { class: "then" }, `“${name}”`), el("span", { class: "now" }, "Now"), open),
        );
      });
      list.append(row);
    }
  }
  const back = el("button", { class: "pill small ghost" }, "Back");
  back.addEventListener("click", () => void showHistory(host));
  dialog(`Since “${name}”`, [el("div", { class: "ver-diff" }, list, view)], [back, el("span", { class: "grow" })]);
}

// ---------- Comments ----------

const AUTHOR_KEY = "hohe.commentAuthor";
function author(): string {
  try {
    return localStorage.getItem(AUTHOR_KEY) ?? "";
  } catch {
    return "";
  }
}

/** All comments, or the ones on `on` with a box to add one. */
export async function showComments(host: HistoryHost, on?: string, showResolved = false) {
  const all = await run(host, host.comments);
  if (!all) return;
  const again = () => void showComments(host, on, showResolved);
  const scoped: Comments = on ? { [on]: all[on] ?? [] } : all;
  const rows = sortComments(scoped, showResolved);
  const list = el("div", { class: "shortcuts-list ver-comments" });
  if (!rows.length) list.append(el("p", { class: "side-note" }, on ? "No comments on this yet." : showResolved ? "No comments yet." : "No open comments."));
  for (const { on: key, c } of rows) {
    const target = el("button", { class: "link-btn", title: "Open it" }, label(key));
    target.addEventListener("click", () => {
      document.querySelector(".ver-dialog")?.remove();
      host.open(key);
    });
    const resolve = el("button", { class: "pill small ghost" }, c.resolved ? "Reopen" : "Resolve");
    resolve.addEventListener("click", () => void run(host, () => host.resolveComment(c.id, !c.resolved)).then(again));
    const del = el("button", { class: "pill small ghost", title: "Delete the comment" }, "Delete");
    del.addEventListener("click", () => void run(host, () => host.deleteComment(c.id)).then(again));
    list.append(
      el(
        "div",
        { class: `ver-comment${c.resolved ? " resolved" : ""}` },
        el("div", { class: "ver-text" }, el("strong", {}, c.author), el("span", { class: "subtle" }, ` ${when(c.created)}`), on ? "" : el("span", { class: "subtle" }, " on "), on ? "" : target),
        el("p", {}, c.text),
        el("div", { class: "ver-actions" }, resolve, del),
      ),
    );
  }
  const body: HTMLElement[] = [list];
  if (on) {
    const who = el("input", { type: "text", placeholder: "Your name", value: author() }) as HTMLInputElement;
    const text = el("textarea", { rows: "3", placeholder: "Add a comment" }) as HTMLTextAreaElement;
    const add = el("button", { class: "pill small" }, "Comment");
    const post = () => {
      try {
        localStorage.setItem(AUTHOR_KEY, who.value.trim());
      } catch {
        /* the name is only a convenience */
      }
      void run(host, () => host.addComment(on, who.value, text.value, now())).then((r) => r && again());
    };
    add.addEventListener("click", post);
    text.addEventListener("keydown", (e) => {
      if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) post();
    });
    body.push(el("div", { class: "ver-add" }, text, el("div", { class: "ver-bar" }, who, add)));
    queueMicrotask(() => text.focus());
  }
  const toggle = el("button", { class: "pill small ghost" }, showResolved ? "Hide resolved" : "Show resolved");
  toggle.addEventListener("click", () => void showComments(host, on, !showResolved));
  const done = el("button", { class: "pill small ghost" }, "Done");
  const d = dialog(on ? `Comments on ${label(on)}` : "Comments", body, [toggle, el("span", { class: "grow" }), done]);
  done.addEventListener("click", () => d.remove());
}
