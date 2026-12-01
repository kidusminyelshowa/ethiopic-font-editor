// Types and calls for the Rust commands in src-tauri.

import { invoke } from "@tauri-apps/api/core";
import type { Contour } from "./geometry";
import type { Guide } from "./guides";
import type { GlyphMark, OrganizeView, SmartFilter } from "./organize";

export type StateKind = "linked" | "adjusted" | "detached";
export type Badge = "none" | "dot" | "solid";
export type Part =
  | "stem" | "leg" | "arm" | "bar" | "branch" | "leaf" | "ring" | "bowl" | "diagonal" | "neck" | "break";

export const PARTS: Part[] = [
  "stem", "leg", "arm", "bar", "branch", "leaf", "ring", "bowl", "diagonal", "neck", "break",
];

export interface Metrics {
  units_per_em: number;
  pa_top: number;
  pa_bottom: number;
  /** Degrees, positive leaning right. Per master. */
  italic_angle?: number;
}

export interface AppInfo {
  appVersion: string;
  coreVersion: string;
  familyCount: number;
  alterationCount: number;
}

export interface Outline {
  d: string;
  advanceWidth: number;
}

export interface OrderHeader {
  order: string;
  number: number;
  name: string;
  /** A labialized or -oa column. */
  extra: boolean;
}

export interface GridCell {
  order: string;
  codepoint: string | null;
  state: StateKind;
  badge: Badge;
  note?: string;
  outline?: Outline;
}

export interface GridRow {
  family: string;
  name: string;
  /** The base the row is drawn from; Sebatbeit and Gurage rows share one. */
  base: string;
  group: string | null;
  section: CharSetId;
  cells: GridCell[];
}

export type CharSetId =
  | "geez"
  | "ethiopic-letters"
  | "ethiopic-labialized"
  | "ethiopic-marks"
  | "supplement"
  | "extended"
  | "extended-a"
  | "extended-b"
  | "latin"
  | "latin-supplement"
  | "latin-extended-a";

export interface CharSetInfo {
  id: CharSetId;
  name: string;
  range: string;
  count: number;
  enabled: boolean;
}

export type LanguageId = "amharic" | "tigrinya" | "gurage";

export interface LanguageInfo {
  id: LanguageId;
  name: string;
  count: number;
  enabled: boolean;
}

export interface FontInfo {
  family_name: string;
  style_name: string;
  version: number;
  designer: string;
  /** Word space in font units; null for 0.3 em. */
  space_width?: number | null;
  vendor_id?: string;
  copyright?: string;
  trademark?: string;
  manufacturer?: string;
  description?: string;
  license?: string;
  license_url?: string;
  vendor_url?: string;
  designer_url?: string;
  /** Family names by language tag ("am", "ti", "om"). */
  localized_family?: Record<string, string>;
  weight_class?: number | null;
  width_class?: number | null;
  embedding?: "installable" | "editable" | "previewPrint" | "restricted";
  vertical?: VerticalOverrides;
  excluded?: string[];
  export_profiles?: ExportProfile[];
}

export type ExportFormat = "ttf" | "woff" | "variable" | "variable-woff" | "ufo";

export interface ExportProfile {
  name: string;
  formats: ExportFormat[];
  instances: boolean;
  folder: string;
  remove_overlap: boolean;
  languages: ("amharic" | "tigrinya" | "gurage")[];
}

export interface VerticalOverrides {
  ascender?: number | null;
  descender?: number | null;
  line_gap?: number | null;
  win_ascent?: number | null;
  win_descent?: number | null;
}

export interface VerticalMetrics {
  ascender: number;
  descender: number;
  lineGap: number;
  winAscent: number;
  winDescent: number;
  yMax: number;
  yMin: number;
}

export interface ClippedGlyph {
  ch: string;
  master: string;
  yMax: number;
  yMin: number;
}

export interface FontProperties {
  info: FontInfo;
  metrics: Metrics;
  defaultFamilyName: string;
  glyphs: number;
  drawn: number;
  vertical: VerticalMetrics;
  clipped: ClippedGlyph[];
}

export interface SymbolCell {
  id: string;
  codepoint: string;
  name: string;
  outline?: Outline;
}

export interface FidelGrid {
  metrics: Metrics;
  orders: OrderHeader[];
  rows: GridRow[];
  symbols: SymbolCell[];
  charsets: CharSetInfo[];
  languages: LanguageInfo[];
}

export interface RecipeStep {
  id: string;
  name: string;
  drawn: boolean;
}

export interface FidelDetail {
  family: string;
  familyName: string;
  baseGlyph: string | null;
  group: string | null;
  order: string;
  orderNumber: number;
  orderName: string;
  codepoint: string | null;
  state: StateKind;
  badge: Badge;
  note: string | null;
  recipe: RecipeStep[];
  nudgeCount: number;
  builtOn: OrderRef | null;
  builtOnBy: OrderRef[];
  builtOnChoices: OrderRef[];
  /** Drawn by hand: opens as its own outline. */
  drawnByHand: boolean;
  /** The order rule's variants, when it has more than one. */
  variants: { index: number; label: string }[];
  /** The variant this family uses. */
  variant: number;
}

export interface OrderRef {
  order: string;
  orderName: string;
  codepoint: string | null;
}

export type DrawingKind = "base" | "alteration" | "symbol" | "fidel" | "component" | "brace" | "alternate";
export type DrawingTarget = { kind: DrawingKind; id: string };

/** A Pa-height zone: the height where a kind of alteration lands (shortened legs end, cricks bend). */
export interface Zone {
  id: string;
  name: string;
  /** Height in font units. */
  position: number;
  /** Snapping band around it, in font units. */
  size: number;
}

export type ComponentKind = "leaf" | "cap" | "corner";

/** One placement of a component on a base. */
export interface ComponentRef {
  id: number;
  component: string;
  at: { x: number; y: number };
  scale?: number;
  rotate?: number;
  flip_x?: boolean;
  flip_y?: boolean;
  /** The base contour it sits on; deforms of that contour carry it along. */
  on?: number | null;
  /** Settings of the part's own axes here. */
  values?: Record<string, number>;
}

export interface Features {
  code: string;
  classes: Record<string, string[]>;
  /** `script/language`, as `ethi/AMH`. */
  languages: string[];
  set_names: Record<string, string>;
}

export interface FeatureMessage {
  /** Line and column in the hand-written code; null in the generated part. */
  line: number | null;
  column: number | null;
  message: string;
  error: boolean;
}

export interface FeaturesView {
  features: Features;
  generated: string;
  /** Script, language tag, name. */
  languages: [string, string, string][];
  /** `@L.ha` and its members. */
  kernClasses: [string, string][];
  tags: string[];
  messages: FeatureMessage[];
  ok: boolean;
}

/** One way a part varies inside a master, such as a leaf's size. */
export interface PartAxis {
  name: string;
  min: number;
  default: number;
  max: number;
  /** Tag of a font axis it follows. */
  follows?: string | null;
}

export interface PartStateView {
  location: Record<string, number>;
  /** Why it does not interpolate with the main drawing. */
  problem: string | null;
}

export interface PartView {
  id: string;
  axes: PartAxis[];
  states: PartStateView[];
  /** Tag and name of each font axis. */
  fontAxes: [string, string][];
}

export interface PlacedComponent {
  placement: ComponentRef;
  name: string;
  kind: ComponentKind | null;
  /** Placed outline, in base coordinates. */
  d: string;
}

/** `=ሀ`, `=ሀ+10`, `=|ሀ` or `=600`. */
export interface MetricKeys {
  left?: string | null;
  right?: string | null;
  width?: string | null;
}

export type CornerSide = "outer" | "inner" | "both";

/** An adjustment to one rule placement. */
export interface Tweak {
  dx: number;
  dy: number;
  scale: number;
  flip: boolean;
  values?: Record<string, number>;
}

/** One place a component lands by rule on a base. */
export interface RuleEnd {
  component: string;
  name: string;
  kind: ComponentKind;
  key: string;
  /** "Bar · Right end". */
  label: string;
  on: boolean;
  tweak: Tweak;
  /** Placed outline, in base coordinates. */
  d: string;
}

export interface ComponentSummary {
  id: string;
  name: string;
  kind: ComponentKind;
  drawn: boolean;
  uses: number;
  axes: PartAxis[];
}

export interface DrawingView {
  target: DrawingTarget;
  /** Pa-height zones for snapping and display. */
  zones?: Zone[];
  /** For a base: the components placed on it. */
  components?: PlacedComponent[];
  title: string;
  subtitle: string;
  contours: Contour[];
  advanceWidth: number | null;
  metrics: Metrics;
  context?: {
    family: string;
    familyName: string;
    d: string;
    advanceWidth: number;
    /** Where the alteration attaches on this family; its contours are relative to it. */
    origin: { x: number; y: number };
    /** The automatic attach point, before the family's offset. */
    autoOrigin: { x: number; y: number };
  };
  /** A generated fidel opened in place: points move (as nudges), none are added or removed. */
  generated: boolean;
  /** Ends of deformed strokes on a generated fidel, to drag. */
  handles: DeformHandle[];
  /** For a base made from another row's base (ሸ from ሰ). */
  derived?: { from: string; fromName: string; fromGlyph: string; adds: [string, string][]; follows: boolean };
  /** For bases and symbols: sidebearings and width set by other glyphs. */
  metricKeys?: { keys: MetricKeys; errors: Partial<Record<keyof MetricKeys, string>> };
  /** For bases and symbols: `top` where accents attach, `_top` where this accent joins. */
  anchors?: Record<string, { x: number; y: number }>;
  /** For a letter built from parts: the base letter and accents, and the built outline. */
  built?: { parts: string[]; d: string; ink?: [number, number] | null };
  /** For a component: where it lands by rule, and how many times. */
  rule?: { landsOn: Part[]; corners: CornerSide; uses: number };
}

export interface DeformHandle {
  alteration: string;
  at: { x: number; y: number };
  /** Moves up and down (a short leg's end) rather than sideways. */
  vertical: boolean;
  offset: { x: number; y: number };
}

export interface AlterationSummary {
  id: string;
  name: string;
  verb: string;
  drawable: boolean;
  drawn: boolean;
  orders: string[];
  users: number;
  forkedFrom?: string;
  /** Deforms: the zone it lands on and how far it pulls (null: automatic). */
  zone?: string;
  amount?: number;
}

export type Effect = "regenerates" | "regenerates-keeping-nudges" | "untouched";

export interface ImpactView {
  family: string;
  familyName: string;
  order: string;
  codepoint: string | null;
  state: StateKind;
  effect: Effect;
}

export type Scope =
  | { kind: "everywhere" }
  | { kind: "order"; order: string }
  | { kind: "family"; family: string }
  | { kind: "fidel"; family: string; order: string };

export interface FidelPreview {
  order: string;
  orderName: string;
  codepoint: string | null;
  outline?: Outline;
  issues: string[];
}

export interface ProjectInfo {
  name: string;
  path: string | null;
  dirty: boolean;
}

export interface ExportSummary {
  path: string;
  familyName: string;
  exported: number;
  skipped: number;
}

export interface Axis {
  tag: string;
  name: string;
  min: number;
  default: number;
  max: number;
  /** User value to design value. */
  map?: [number, number][];
}

export interface MasterInfo {
  id: string;
  name: string;
  /** Design units by axis tag. */
  location: Record<string, number>;
}

export interface InstanceInfo {
  name: string;
  /** User units by axis tag. */
  location: Record<string, number>;
  export: boolean;
}

export interface DesignData {
  axes: Axis[];
  masters: MasterInfo[];
  instances: InstanceInfo[];
  active: number;
  default: number | null;
  problem: string | null;
  incompatible: { drawing: string; masters: string[] }[];
}

export interface MasterDrawing {
  master: string;
  d: string;
  advance: number | null;
  problem: string | null;
  isDefault: boolean;
  contours: Contour[];
  /** Set for a brace layer: its id. */
  brace?: string;
}

export interface VariableSummary {
  path: string;
  familyName: string;
  exported: number;
  skipped: number;
  fixed: string[];
}

export type KernSide = "left" | "right";

/** One kerning value. A side is a character, or `@` and a class name. */
export interface KernPair {
  left: string;
  right: string;
  value: number;
}

export interface KernClass {
  name: string;
  /** Members as one string. */
  members: string;
}

/** Automatic spacing settings and the corpus counts. */
export interface Spacing {
  reference: string;
  depth: number;
  strength: number;
  min_kern: number;
  pair_count: number;
  letters?: [string, number][];
  pairs?: [string, number][];
}

export interface KernProposal {
  left: string;
  right: string;
  value: number;
  count: number;
}

export interface KerningData {
  leftClasses: KernClass[];
  rightClasses: KernClass[];
  pairs: KernPair[];
}

export const api = {
  setBuiltOn: (family: string, order: string, on: string | null) =>
    invoke<FidelDetail>("set_built_on", { family, order, on }),
  detachFidel: (family: string, order: string) => invoke<FidelDetail>("detach_fidel", { family, order }),
  relinkFidel: (family: string, order: string) => invoke<FidelDetail>("relink_fidel", { family, order }),
  alterationImpacts: (id: string) => invoke<ImpactView[]>("alteration_impacts", { id }),
  baseImpacts: (id: string) => invoke<ImpactView[]>("base_impacts", { id }),
  forkAlteration: (id: string, scope: Scope) => invoke<string>("fork_alteration", { id, scope }),
  rejoinAlteration: (id: string) => invoke<string>("rejoin_alteration", { id }),
  exportFont: (path: string) => invoke<ExportSummary>("export_font", { path }),
  /** Font bytes of everything drawn so far; empty when nothing is drawn. */
  proofFont: (location?: Record<string, number> | null) => invoke<ArrayBuffer>("proof_font", { location: location ?? null }),
  getDesign: () => invoke<DesignData>("get_design"),
  masterDrawings: (target: DrawingTarget) => invoke<MasterDrawing[]>("master_drawings", { target }),
  matchMasters: (target: DrawingTarget) => invoke<number>("match_masters", { target }),
  setAxis: (oldTag: string | null, axis: Axis) => invoke<DesignData>("set_axis", { oldTag, axis }),
  removeAxis: (tag: string) => invoke<DesignData>("remove_axis", { tag }),
  addMaster: (name: string, location: Record<string, number>) => invoke<DesignData>("add_master", { name, location }),
  setMaster: (index: number, name: string, location: Record<string, number>) =>
    invoke<DesignData>("set_master", { index, name, location }),
  removeMaster: (index: number) => invoke<DesignData>("remove_master", { index }),
  switchMaster: (index: number) => invoke<DesignData>("switch_master", { index }),
  setInstances: (instances: InstanceInfo[]) => invoke<DesignData>("set_instances", { instances }),
  exportVariable: (path: string) => invoke<VariableSummary>("export_variable", { path }),
  exportInstances: (dir: string) => invoke<string[]>("export_instances", { dir }),
  projectInfo: () => invoke<ProjectInfo>("project_info"),
  newProject: () => invoke<ProjectInfo>("new_project"),
  openProject: (path: string) => invoke<ProjectInfo>("open_project", { path }),
  saveProject: (path?: string) => invoke<ProjectInfo>("save_project", { path: path ?? null }),
  appInfo: () => invoke<AppInfo>("app_info"),
  fidelGrid: () => invoke<FidelGrid>("fidel_grid"),
  fidelDetail: (family: string, order: string) => invoke<FidelDetail>("fidel_detail", { family, order }),
  listAlterations: () => invoke<AlterationSummary[]>("list_alterations"),
  getDrawing: (target: DrawingTarget, contextFamily?: string) =>
    invoke<DrawingView>("get_drawing", { target, contextFamily: contextFamily ?? null }),
  setDrawing: (target: DrawingTarget, contours: Contour[]) => invoke<void>("set_drawing", { target, contours }),
  setAdvance: (target: DrawingTarget, advanceWidth: number) => invoke<void>("set_advance", { target, advanceWidth }),
  setCoverage: (sets: CharSetId[], languages: LanguageId[]) =>
    invoke<FidelGrid>("set_coverage", { sets, languages }),
  setAttachOffset: (family: string, alteration: string, offset: { x: number; y: number }) =>
    invoke<void>("set_attach_offset", { family, alteration, offset }),
  fontProperties: () => invoke<FontProperties>("font_properties"),
  slantMaster: (degrees: number) => invoke<void>("slant_master", { degrees }),
  emboldenMaster: (delta: number) => invoke<void>("embolden_master", { delta }),
  setFontProperties: (info: FontInfo, paTop: number, paBottom: number, italicAngle?: number) =>
    invoke<void>("set_font_properties", { info, paTop, paBottom, italicAngle: italicAngle ?? null }),
  familyPreview: (family: string) => invoke<FidelPreview[]>("family_preview", { family }),
  setRuleVariant: (family: string, order: string, variant: number) =>
    invoke<FidelDetail>("set_rule_variant", { family, order, variant }),
  /** Remove overlap, booleans, offset, expand stroke or knife, done by the core. */
  pathOp: (op: PathOp) => invoke<Contour[]>("path_op", { op }),
  /** Pick one of the order's forms, or `null` to draw it by hand. */
  setForm: (family: string, order: string, variant: number | null) =>
    invoke<FidelDetail>("set_form", { family, order, variant }),
  setDeform: (id: string, zone: string | null, amount: number | null) => invoke<void>("set_deform", { id, zone, amount }),
  setZone: (id: string, position: number, name?: string) =>
    invoke<Zone[]>("set_zone", { id, name: name ?? null, position }),
  /** A drawing's own guides and the global ones. */
  getGuides: (drawing: string) => invoke<{ local: Guide[]; global: Guide[] }>("get_guides", { drawing }),
  setGuides: (drawing: string, local: Guide[], global: Guide[]) => invoke<void>("set_guides", { drawing, local, global }),
  getBackground: (drawing: string) => invoke<Contour[]>("get_background", { drawing }),
  setBackground: (drawing: string, contours: Contour[]) => invoke<void>("set_background", { drawing, contours }),
  listComponents: () => invoke<ComponentSummary[]>("list_components"),
  addComponent: (name: string, kind: ComponentKind) => invoke<string>("add_component", { name, kind }),
  removeComponent: (id: string) => invoke<void>("remove_component", { id }),
  setComponentRule: (id: string, landsOn: Part[], corners: CornerSide) =>
    invoke<void>("set_component_rule", { id, landsOn, corners }),
  setComponentEnd: (id: string, key: string, on: boolean, tweak: Tweak) =>
    invoke<void>("set_component_end", { id, key, on, tweak }),
  setAnchors: (target: DrawingTarget, anchors: Record<string, { x: number; y: number }>) =>
    invoke<void>("set_anchors", { target, anchors }),
  buildAccents: () => invoke<number>("build_accents"),
  setBuiltFrom: (id: string, parts: string) => invoke<void>("set_built_from", { id, parts }),
  decomposeSymbol: (id: string) => invoke<void>("decompose_symbol", { id }),
  markPreview: (target: DrawingTarget, contours: Contour[], partner: string) =>
    invoke<string | null>("mark_preview", { target, contours, partner }),
  getFeatures: () => invoke<FeaturesView>("get_features"),
  setFeatures: (features: Features) => invoke<FeaturesView>("set_features", { features }),
  getPart: (id: string) => invoke<PartView>("get_part", { id }),
  alternatesOf: (target: DrawingTarget) =>
    invoke<{ of: string | null; list: [string, string][]; duplicates: [string, string[]][] }>("alternates_of", { target }),
  addAlternate: (of: string, suffix: string) => invoke<string>("add_alternate", { of, suffix }),
  removeAlternate: (id: string) => invoke<void>("remove_alternate", { id }),
  setSymbolCodepoint: (id: string, codepoint: string) => invoke<void>("set_symbol_codepoint", { id, codepoint }),
  qaReport: () => invoke<QaReport>("qa_report"),
  aiStatus: () => invoke<AiStatus>("ai_status"),
  setAiKey: (provider: AiProvider, key: string) => invoke<void>("set_ai_key", { provider, key }),
  setAiSettings: (provider: AiProvider, model: string) => invoke<void>("set_ai_settings", { provider, model }),
  aiGlyphs: () => invoke<AiGlyph[]>("ai_glyphs"),
  aiReview: (sheet: string) => invoke<AiReview>("ai_review", { sheet }),
  aiSpacing: (proof: string, sample: string) => invoke<AiProposals>("ai_spacing", { proof, sample }),
  pythonInfo: (python: string | null) => invoke<PythonInfo | null>("python_info", { python }),
  runScript: (code: string, selection: string[], python: string | null) => invoke<ScriptRun>("run_script", { code, selection, python }),
  listScripts: () => invoke<{ name: string }[]>("list_scripts"),
  readScript: (name: string) => invoke<string>("read_script", { name }),
  saveScript: (name: string, code: string) => invoke<string>("save_script", { name, code }),
  deleteScript: (name: string) => invoke<void>("delete_script", { name }),
  listPlugins: () => invoke<Plugin[]>("list_plugins"),
  installPlugin: (folder: string) => invoke<Plugin[]>("install_plugin", { folder }),
  removePlugin: (id: string) => invoke<Plugin[]>("remove_plugin", { id }),
  setPluginEnabled: (id: string, enabled: boolean) => invoke<Plugin[]>("set_plugin_enabled", { id, enabled }),
  runPlugin: (id: string, selection: string[], python: string | null) => invoke<ScriptRun>("run_plugin", { id, selection, python }),
  history: () => invoke<HistoryView>("history"),
  saveVersion: (name: string, note: string, created: string) => invoke<HistoryView>("save_version", { name, note, created }),
  restoreVersion: (id: number, created: string) => invoke<HistoryView>("restore_version", { id, created }),
  startBranch: (name: string, from: number | null, created: string) => invoke<HistoryView>("start_branch", { name, from, created }),
  switchBranch: (name: string, created: string) => invoke<HistoryView>("switch_branch", { name, created }),
  versionDiff: (id: number) => invoke<Change[]>("version_diff", { id }),
  versionOutlines: (id: number, what: string) => invoke<VersionOutlines>("version_outlines", { id, what }),
  comments: () => invoke<Comments>("comments"),
  addComment: (on: string, author: string, text: string, created: string) => invoke<Comments>("add_comment", { on, author, text, created }),
  resolveComment: (id: number, resolved: boolean) => invoke<Comments>("resolve_comment", { id, resolved }),
  deleteComment: (id: number) => invoke<Comments>("delete_comment", { id }),
  aiDraft: (target: string, ch: string, reference: string) => invoke<AiDraft>("ai_draft", { target, ch, reference }),
  setExportProfiles: (profiles: ExportProfile[]) => invoke<void>("set_export_profiles", { profiles }),
  runExportProfile: (index: number, dir: string | null) => invoke<{ files: string[]; problems: string[] }>("run_export_profile", { index, dir }),
  excludedChars: () => invoke<string[]>("excluded_chars"),
  setExcluded: (ch: string, excluded: boolean) => invoke<void>("set_excluded", { ch, excluded }),
  exportUfo: (path: string, family: string) => invoke<string[]>("export_ufo", { path, family }),
  importFont: (path: string, mode: "drawings" | "backgrounds") =>
    invoke<{ drawn: number; backgrounds: number; kept: number; unused: number; kerning: number; masters: number }>("import_font", { path, mode }),
  addBrace: (of: DrawingTarget, location: Record<string, number>) => invoke<string>("add_brace", { of, location }),
  removeBrace: (id: string) => invoke<void>("remove_brace", { id }),
  drawingAt: (target: DrawingTarget, location: Record<string, number>) => invoke<string>("drawing_at", { target, location }),
  partPreview: (id: string, values: Record<string, number>) => invoke<string>("part_preview", { id, values }),
  setPartAxes: (id: string, axes: PartAxis[]) => invoke<PartView>("set_part_axes", { id, axes }),
  addPartState: (id: string, location: Record<string, number>) => invoke<PartView>("add_part_state", { id, location }),
  setPartState: (id: string, index: number, location: Record<string, number>) =>
    invoke<PartView>("set_part_state", { id, index, location }),
  removePartState: (id: string, index: number) => invoke<PartView>("remove_part_state", { id, index }),
  ruleEnds: (base: string) => invoke<RuleEnd[]>("rule_ends", { base }),
  setMetricKeys: (target: DrawingTarget, keys: MetricKeys) => invoke<void>("set_metric_keys", { target, keys }),
  copyKerningToMasters: () => invoke<number>("copy_kerning_to_masters", {}),
  copyMetricsToMasters: (target: DrawingTarget) => invoke<number>("copy_metrics_to_masters", { target }),
  setBaseFollows: (base: string, follows: boolean) => invoke<void>("set_base_follows", { base, follows }),
  testInstall: () => invoke<{ path: string; familyName: string; exported: number }>("test_install"),
  getKerning: () => invoke<KerningData>("get_kerning"),
  getSpacing: () => invoke<Spacing>("get_spacing"),
  setSpacing: (spacing: Spacing) => invoke<Spacing>("set_spacing", { spacing }),
  readCorpus: (text: string) => invoke<Spacing>("read_corpus", { text }),
  autoSpace: (only: DrawingTarget[] | null) => invoke<number>("auto_space", { only }),
  proposeKerning: () => invoke<KernProposal[]>("propose_kerning"),
  applyKerning: (proposals: KernProposal[]) => invoke<KerningData>("apply_kerning", { proposals }),
  setKernPair: (left: string, right: string, value: number | null) =>
    invoke<KerningData>("set_kern_pair", { left, right, value }),
  setKernClass: (side: KernSide, name: string, members: string, rename?: string) =>
    invoke<KerningData>("set_kern_class", { side, name, members, rename: rename ?? null }),
  getOrganize: () => invoke<OrganizeView>("get_organize"),
  setMark: (key: string, mark: GlyphMark) => invoke<OrganizeView>("set_mark", { key, mark }),
  setSmartFilters: (filters: SmartFilter[]) => invoke<OrganizeView>("set_smart_filters", { filters }),
  setSymbolComponents: (symbol: string, placements: ComponentRef[]) =>
    invoke<void>("set_symbol_components", { symbol, placements }),
  setFidelComponents: (fidel: string, placements: ComponentRef[]) =>
    invoke<void>("set_fidel_components", { fidel, placements }),
  setBaseComponents: (base: string, placements: ComponentRef[]) =>
    invoke<void>("set_base_components", { base, placements }),
};

export function sameTarget(a: DrawingTarget | null, b: DrawingTarget | null): boolean {
  return !!a && !!b && a.kind === b.kind && a.id === b.id;
}

export type BooleanKind = "union" | "subtract" | "intersect" | "exclude";
export type StrokeJoin = "miter" | "round" | "bevel";
export type PathOp =
  | { op: "remove-overlap"; contours: Contour[] }
  | { op: "boolean"; a: Contour[]; b: Contour[]; kind: BooleanKind; firstId: number }
  | { op: "offset"; contours: Contour[]; distance: number; join: StrokeJoin; firstId: number }
  | { op: "expand-stroke"; contours: Contour[]; width: number; join: StrokeJoin; firstId: number }
  | { op: "knife"; contours: Contour[]; from: { x: number; y: number }; to: { x: number; y: number }; firstId: number };

export type QaTarget = { kind: "fidel"; family: string; order: string } | { kind: "symbol"; id: string };

export interface QaItem {
  severity: "error" | "warning" | "info";
  category: string;
  message: string;
  ch?: string;
  target?: QaTarget;
}

export interface QaReport {
  items: QaItem[];
  errors: number;
  warnings: number;
}

export type AiProvider = "anthropic" | "openrouter";

export interface AiStatus {
  provider: AiProvider;
  model: string;
  hasKey: boolean;
  fromEnv: boolean;
  defaultOpenrouterModel: string;
}

export interface AiGlyph {
  target: string;
  ch: string;
  advance: number;
  lsb: number;
  rsb: number;
  bottom: number;
  top: number;
}

export interface AiUsage {
  inputTokens: number;
  outputTokens: number;
  /** US dollars; 0 for a free model. */
  costUsd: number;
}

export interface AiReviewItem {
  ch: string;
  category: string;
  severity: "error" | "warning" | "info";
  message: string;
  suggestion: string;
}

export interface AiReview {
  summary: string;
  items: AiReviewItem[];
  usage: AiUsage;
}

export interface PythonInfo {
  python: string;
  version: string;
  /** Where saved scripts and plug-ins are kept. */
  folder: string;
}

export interface ScriptRun {
  output: string;
  ok: boolean;
  timedOut: boolean;
  changed: boolean;
}

export interface Plugin {
  id: string;
  name: string;
  version: string;
  description: string;
  kind: "script" | "filter";
  enabled: boolean;
  problem?: string;
}

export interface Version {
  id: number;
  name: string;
  note?: string;
  created: string;
  branch: string;
  parent?: number;
}

export interface HistoryView {
  branch: string;
  head: number | null;
  branches: string[];
  /** Newest first. */
  versions: Version[];
  unsaved: boolean;
}

export interface Change {
  /** `base:ha`, `fidel:ha/kaib`, or a setting such as `kerning`. */
  what: string;
  how: "added" | "removed" | "changed";
}

export interface VersionOutlines {
  old: { path: string; advance: number } | null;
  new: { path: string; advance: number } | null;
}

export interface Comment {
  id: number;
  author: string;
  text: string;
  created: string;
  resolved?: boolean;
}

/** Comments by what they are on: `base:ha`, `fidel:ha/kaib`. */
export type Comments = Record<string, Comment[]>;

export interface AiDraft {
  target: string;
  contours: Contour[];
  /** y-up path data, for a preview. */
  preview: string;
  advance: number;
  upm: number;
  notes: string;
  usage: AiUsage;
}

export interface AiProposals {
  summary: string;
  spacing: { ch: string; target: string; lsb: number; rsb: number; reason: string }[];
  kerning: { left: string; right: string; value: number; reason: string }[];
  usage: AiUsage;
}
