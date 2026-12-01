// Export profiles: saved sets of formats, instances, folder and filters,
// run one at a time or all at once.

import type { ExportFormat, ExportProfile } from "./api";
import { el } from "./dom";

export const FORMATS: [ExportFormat, string][] = [
  ["ttf", "TTF"],
  ["woff", "WOFF"],
  ["variable", "Variable TTF"],
  ["variable-woff", "Variable WOFF"],
  ["ufo", "UFO"],
];

const LANGS: [ExportProfile["languages"][number], string][] = [
  ["amharic", "Amharic"],
  ["tigrinya", "Tigrinya"],
  ["gurage", "Gurage"],
];

export function newProfile(existing: ExportProfile[]): ExportProfile {
  const names = new Set(existing.map((p) => p.name));
  let name = existing.length ? "Web" : "Release";
  for (let i = 2; names.has(name); i++) name = `Profile ${i}`;
  return {
    name,
    formats: name === "Web" ? ["woff"] : ["ttf"],
    instances: true,
    folder: "",
    remove_overlap: true,
    languages: [],
  };
}

/** One line saying what a profile writes. */
export function describeProfile(p: ExportProfile): string {
  const formats = FORMATS.filter(([f]) => p.formats.includes(f)).map(([, n]) => n);
  const parts = [formats.length ? formats.join(", ") : "No format"];
  if (p.languages.length) parts.push(`${LANGS.filter(([l]) => p.languages.includes(l)).map(([, n]) => n).join(" + ")} only`);
  if (p.remove_overlap) parts.push("overlaps removed");
  return parts.join(" · ");
}

export interface ProfileHost {
  profiles: ExportProfile[];
  save: (profiles: ExportProfile[]) => Promise<void>;
  run: (index: number, dir: string | null) => Promise<{ files: string[]; problems: string[] }>;
  chooseFolder: () => Promise<string | null>;
  toast: (msg: string, kind?: "error") => void;
}

export function showExportProfiles(host: ProfileHost): void {
  document.querySelector(".profiles-dialog")?.remove();
  const profiles = host.profiles.map((p) => ({ ...p, formats: [...p.formats], languages: [...p.languages] }));
  if (!profiles.length) profiles.push(newProfile([]));
  const close = () => dialog.remove();
  const persist = () => host.save(profiles).catch((e) => host.toast(String(e), "error"));
  const list = el("div", { class: "shortcuts-list profiles-list" });

  const runOne = async (i: number): Promise<number> => {
    let dir: string | null = null;
    if (!profiles[i].folder.trim()) {
      dir = await host.chooseFolder();
      if (!dir) return -1;
    }
    const r = await host.run(i, dir);
    for (const p of r.problems) host.toast(`${profiles[i].name}: ${p}`, "error");
    return r.files.length;
  };

  const render = () => {
    list.replaceChildren();
    profiles.forEach((p, i) => {
      const name = el("input", { type: "text", value: p.name, class: "profile-name", "aria-label": "Profile name" }) as HTMLInputElement;
      name.addEventListener("change", () => {
        p.name = name.value.trim() || p.name;
        void persist();
      });
      const chip = (label: string, on: boolean, toggle: () => void, title?: string) => {
        const b = el("button", { class: `proof-flag${on ? " on" : ""}`, "aria-pressed": String(on), ...(title ? { title } : {}) }, label);
        b.addEventListener("click", () => {
          toggle();
          void persist();
          render();
        });
        return b;
      };
      const formats = FORMATS.map(([f, label]) =>
        chip(label, p.formats.includes(f), () => {
          p.formats = p.formats.includes(f) ? p.formats.filter((x) => x !== f) : [...p.formats, f];
        }),
      );
      const langs = LANGS.map(([l, label]) =>
        chip(label, p.languages.includes(l), () => {
          p.languages = p.languages.includes(l) ? p.languages.filter((x) => x !== l) : [...p.languages, l];
        }, `Keep only the letters ${label} uses`),
      );
      const filters = [
        chip("Instances", p.instances, () => (p.instances = !p.instances), "Each instance set to export, not only the default master"),
        chip("Remove overlap", p.remove_overlap, () => (p.remove_overlap = !p.remove_overlap), "Merge overlapping contours in static fonts"),
      ];
      const folder = el("button", { class: "pill small ghost profile-folder", title: p.folder || "Ask for a folder each time" }, p.folder ? p.folder.split(/[\\/]/).pop()! : "Ask each time");
      folder.addEventListener("click", async () => {
        const d = await host.chooseFolder();
        if (d) {
          p.folder = d;
          void persist();
          render();
        }
      });
      const clear = el("button", { class: "pill small ghost", title: "Ask for a folder each time" }, "×");
      clear.hidden = !p.folder;
      clear.addEventListener("click", () => {
        p.folder = "";
        void persist();
        render();
      });
      const run = el("button", { class: "pill small" }, "Export");
      run.addEventListener("click", async () => {
        try {
          const n = await runOne(i);
          if (n >= 0) host.toast(`${p.name}: wrote ${n} ${n === 1 ? "file" : "files"}.`);
        } catch (e) {
          host.toast(String(e), "error");
        }
      });
      const remove = el("button", { class: "pill small ghost", title: "Delete this profile" }, "Delete");
      remove.addEventListener("click", () => {
        profiles.splice(i, 1);
        void persist();
        render();
      });
      list.append(
        el(
          "div",
          { class: "profile" },
          el("div", { class: "profile-head" }, name, el("span", { class: "subtle profile-desc" }, describeProfile(p))),
          el("div", { class: "profile-row" }, el("span", { class: "profile-label" }, "Formats"), ...formats),
          el("div", { class: "profile-row" }, el("span", { class: "profile-label" }, "Subset"), ...langs),
          el("div", { class: "profile-row" }, el("span", { class: "profile-label" }, "Filters"), ...filters),
          el("div", { class: "profile-row" }, el("span", { class: "profile-label" }, "Folder"), folder, clear, el("span", { class: "grow" }), remove, run),
        ),
      );
    });
  };

  const add = el("button", { class: "pill small ghost" }, "Add profile");
  add.addEventListener("click", () => {
    profiles.push(newProfile(profiles));
    void persist();
    render();
  });
  const all = el("button", { class: "pill small" }, "Export all");
  all.addEventListener("click", async () => {
    let total = 0;
    try {
      for (let i = 0; i < profiles.length; i++) {
        const n = await runOne(i);
        if (n < 0) return;
        total += n;
      }
      host.toast(`Wrote ${total} ${total === 1 ? "file" : "files"} from ${profiles.length} ${profiles.length === 1 ? "profile" : "profiles"}.`);
    } catch (e) {
      host.toast(String(e), "error");
    }
  });
  const done = el("button", { class: "pill small ghost" }, "Done");
  done.addEventListener("click", close);
  const dialog = el(
    "div",
    { class: "shortcuts-dialog profiles-dialog", role: "dialog", "aria-label": "Export profiles" },
    el(
      "div",
      { class: "shortcuts-panel profiles-panel" },
      el("h2", { class: "shortcuts-title" }, "Export profiles"),
      list,
      el("div", { class: "shortcuts-foot" }, add, el("span", { class: "grow" }), done, all),
    ),
  );
  dialog.addEventListener("click", (e) => {
    if (e.target === dialog) close();
  });
  render();
  if (!host.profiles.length) void persist();
  document.body.append(dialog);
}
