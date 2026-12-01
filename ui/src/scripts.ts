/**
 * Python scripting: a macro panel to write and run scripts, saved scripts,
 * and a plug-in manager. Scripts run in the designer's own Python with the
 * `hohe` module; a script's changes apply only when it finishes cleanly.
 */

import type { Plugin, PythonInfo, ScriptRun } from "./api";
import { el } from "./dom";

export interface ScriptHost {
  pythonInfo: (python: string | null) => Promise<PythonInfo | null>;
  run: (code: string, selection: string[], python: string | null) => Promise<ScriptRun>;
  listScripts: () => Promise<{ name: string }[]>;
  readScript: (name: string) => Promise<string>;
  saveScript: (name: string, code: string) => Promise<string>;
  deleteScript: (name: string) => Promise<void>;
  listPlugins: () => Promise<Plugin[]>;
  installPlugin: (folder: string) => Promise<Plugin[]>;
  removePlugin: (id: string) => Promise<Plugin[]>;
  setPluginEnabled: (id: string, enabled: boolean) => Promise<Plugin[]>;
  runPlugin: (id: string, selection: string[], python: string | null) => Promise<ScriptRun>;
  chooseFolder: () => Promise<string | null>;
  /** Keys of what is selected or open: `base:ha`, `symbol:uni1361`. */
  selection: () => string[];
  /** Reload everything after a script changed the font. */
  reload: () => Promise<void>;
  toast: (msg: string, kind?: "error") => void;
}

export const EXAMPLE = `# Scripts run in your Python with the hohe module.
# Changes apply when the script finishes without an error.
from hohe import font

for g in font.glyphs():
    print(g.char, g.target, "advance", g.advance, "lsb", g.lsb, "rsb", g.rsb)

# Widen the selected drawings by 10 units on each side:
# for key in font.selection:
#     d = font.drawing(key)
#     for p in d.points():
#         p["x"] += 10
#     if d.advance is not None:
#         d.advance += 20
#     d.save()
`;

const store = {
  get(k: string): string | null {
    try {
      return localStorage.getItem(k);
    } catch {
      return null;
    }
  },
  set(k: string, v: string) {
    try {
      localStorage.setItem(k, v);
    } catch {
      /* only a convenience */
    }
  },
};
const PYTHON = "hohe.python";
const DRAFT = "hohe.macroDraft";

function python(): string | null {
  return store.get(PYTHON)?.trim() || null;
}

function dialog(title: string, body: HTMLElement[], foot: HTMLElement[], wide = false) {
  document.querySelector(".script-dialog")?.remove();
  const d = el(
    "div",
    { class: "shortcuts-dialog script-dialog", role: "dialog", "aria-label": title },
    el("div", { class: `shortcuts-panel ai-panel script-panel${wide ? " wide" : ""}` }, el("h2", { class: "shortcuts-title" }, title), ...body, el("div", { class: "shortcuts-foot" }, ...foot)),
  );
  d.addEventListener("click", (e) => {
    if (e.target === d) d.remove();
  });
  document.body.append(d);
  return d;
}

/** The first line worth showing from a run: an error's last line, or "Done". */
export function summary(r: ScriptRun): string {
  if (r.timedOut) return "The script took too long and was stopped.";
  if (!r.ok) return r.output.trim().split("\n").filter(Boolean).pop() ?? "The script failed.";
  return r.changed ? "Done. The font changed." : "Done.";
}

async function runAndReport(host: ScriptHost, go: () => Promise<ScriptRun>, out: HTMLElement | null): Promise<ScriptRun | null> {
  try {
    const r = await go();
    if (out) {
      out.textContent = r.output || "(no output)";
      out.classList.toggle("failed", !r.ok);
    }
    host.toast(summary(r), r.ok ? undefined : "error");
    if (r.changed) await host.reload();
    return r;
  } catch (e) {
    host.toast(String(e), "error");
    return null;
  }
}

// ---------- Macro panel ----------

export async function showMacroPanel(host: ScriptHost, open?: { name: string; code: string }) {
  const code = el("textarea", { class: "script-code", spellcheck: "false", rows: "16" }) as HTMLTextAreaElement;
  code.value = open?.code ?? store.get(DRAFT) ?? EXAMPLE;
  code.addEventListener("input", () => store.set(DRAFT, code.value));
  code.addEventListener("keydown", (e) => {
    if (e.key === "Tab") {
      e.preventDefault();
      code.setRangeText("    ", code.selectionStart, code.selectionEnd, "end");
    } else if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      run.click();
    }
  });
  const out = el("pre", { class: "script-output" }, "Output shows here.");
  const name = el("input", { type: "text", placeholder: "Name to save as", value: open?.name ?? "" }) as HTMLInputElement;
  const save = el("button", { class: "pill small ghost", title: "Keep it in the Scripts list" }, "Save");
  save.addEventListener("click", async () => {
    try {
      const n = await host.saveScript(name.value, code.value);
      name.value = n;
      host.toast(`Saved “${n}”`);
    } catch (e) {
      host.toast(String(e), "error");
    }
  });
  const run = el("button", { class: "pill small", title: "Run (Ctrl+Enter)" }, "Run");
  run.addEventListener("click", async () => {
    (run as HTMLButtonElement).disabled = true;
    out.textContent = "Running…";
    await runAndReport(host, () => host.run(code.value, host.selection(), python()), out);
    (run as HTMLButtonElement).disabled = false;
  });
  const pyNote = el("span", { class: "subtle script-python" }, "Looking for Python…");
  void host.pythonInfo(python()).then((info) => {
    pyNote.textContent = info ? `${info.version}` : "Python not found";
    pyNote.title = info ? `Runs with ${info.python}. Saved scripts and plug-ins are in ${info.folder}` : "Install Python 3, or set its path in Scripts > Python";
  });
  const all = el("button", { class: "pill small ghost" }, "Saved scripts");
  all.addEventListener("click", () => void showScripts(host));
  const done = el("button", { class: "pill small ghost" }, "Close");
  const d = dialog("Macro panel", [code, out], [all, pyNote, el("span", { class: "grow" }), name, save, run, done], true);
  done.addEventListener("click", () => d.remove());
  code.focus();
}

// ---------- Saved scripts ----------

export async function showScripts(host: ScriptHost) {
  let list: { name: string }[] = [];
  try {
    list = await host.listScripts();
  } catch (e) {
    host.toast(String(e), "error");
  }
  const rows = el("div", { class: "script-list" });
  if (!list.length) rows.append(el("p", { class: "side-note" }, "No saved scripts yet. Write one in the macro panel and save it."));
  for (const s of list) {
    const run = el("button", { class: "pill small" }, "Run");
    const edit = el("button", { class: "pill small ghost" }, "Edit");
    const del = el("button", { class: "pill small ghost" }, "Delete");
    run.addEventListener("click", async () => {
      const code = await host.readScript(s.name);
      await runAndReport(host, () => host.run(code, host.selection(), python()), null);
    });
    edit.addEventListener("click", async () => void showMacroPanel(host, { name: s.name, code: await host.readScript(s.name) }));
    del.addEventListener("click", async () => {
      await host.deleteScript(s.name).catch((e) => host.toast(String(e), "error"));
      void showScripts(host);
    });
    rows.append(el("div", { class: "script-row" }, el("strong", {}, s.name), el("div", { class: "script-actions" }, run, edit, del)));
  }
  const py = el("input", { type: "text", placeholder: "python3", value: python() ?? "", title: "The Python to run scripts with. Empty finds it." }) as HTMLInputElement;
  const pyNote = el("span", { class: "subtle" }, "");
  const check = async () => {
    store.set(PYTHON, py.value.trim());
    const info = await host.pythonInfo(python()).catch(() => null);
    pyNote.textContent = info ? `${info.version} (${info.python})` : "Not found";
  };
  py.addEventListener("change", () => void check());
  void check();
  const macro = el("button", { class: "pill small ghost" }, "Macro panel");
  macro.addEventListener("click", () => void showMacroPanel(host));
  const done = el("button", { class: "pill small ghost" }, "Done");
  const d = dialog("Scripts", [rows, el("div", { class: "script-bar" }, el("span", { class: "subtle" }, "Python"), py, pyNote)], [macro, el("span", { class: "grow" }), done]);
  done.addEventListener("click", () => d.remove());
}

// ---------- Plug-ins ----------

export async function showPlugins(host: ScriptHost, given?: Plugin[]) {
  let list = given ?? [];
  if (!given) {
    try {
      list = await host.listPlugins();
    } catch (e) {
      host.toast(String(e), "error");
    }
  }
  const again = (p: Promise<Plugin[]>) => p.then((l) => showPlugins(host, l), (e) => host.toast(String(e), "error"));
  const rows = el("div", { class: "script-list" });
  if (!list.length) rows.append(el("p", { class: "side-note" }, "No plug-ins yet. A plug-in is a folder with a plugin.json and a Python file."));
  for (const p of list) {
    const on = el("input", { type: "checkbox", title: p.enabled ? "Turn off" : "Turn on" }) as HTMLInputElement;
    on.checked = p.enabled;
    on.addEventListener("change", () => void again(host.setPluginEnabled(p.id, on.checked)));
    const run = el("button", { class: "pill small", title: p.kind === "filter" ? "Run on the selected glyphs" : "Run on the font" }, "Run");
    (run as HTMLButtonElement).disabled = !p.enabled;
    run.addEventListener("click", async () => {
      const r = await runAndReport(host, () => host.runPlugin(p.id, host.selection(), python()), null);
      if (r && !r.ok) void showPlugins(host);
    });
    const del = el("button", { class: "pill small ghost" }, "Remove");
    del.addEventListener("click", () => void again(host.removePlugin(p.id)));
    rows.append(
      el(
        "div",
        { class: `script-row${p.enabled ? "" : " off"}` },
        el(
          "div",
          { class: "script-text" },
          el("label", { class: "check-row" }, on, el("strong", {}, p.name)),
          el("span", { class: "subtle" }, `${p.kind === "filter" ? "Filter" : "Script"}${p.version ? ` ${p.version}` : ""}`),
          p.description ? el("div", { class: "subtle" }, p.description) : "",
          p.problem ? el("div", { class: "script-problem" }, p.problem) : "",
        ),
        el("div", { class: "script-actions" }, run, del),
      ),
    );
  }
  const install = el("button", { class: "pill small ghost", title: "Pick a plug-in folder to copy in" }, "Install from folder…");
  install.addEventListener("click", async () => {
    const f = await host.chooseFolder();
    if (f) void again(host.installPlugin(f));
  });
  const done = el("button", { class: "pill small ghost" }, "Done");
  const d = dialog("Plug-ins", [rows], [install, el("span", { class: "grow" }), done]);
  done.addEventListener("click", () => d.remove());
}
