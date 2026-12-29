/** Explicit files only; no package resolution or whole-project traversal. */
export interface TypeScriptModulesOptions {
  /** Project root. Defaults to the current working directory. */
  root?: string;
  files: string[];
  /** Named inputs override files at the same normalized path. */
  sources?: TypeScriptNamedSource[];
  sourceFacts?: boolean;
}
/** Half-open UTF-8 byte offsets into the original source, not JS UTF-16 indexes. */
export interface TypeScriptModuleSpan {
  start: number;
  end: number;
}
export interface TypeScriptBindingReference {
  span: TypeScriptModuleSpan;
  runtime: boolean;
  typeOnly: boolean;
}
export interface TypeScriptModuleBinding {
  /** Module-local stable identifier; do not compare IDs across modules or runs. */
  id: number;
  name: string;
  scopeId: number;
  span: TypeScriptModuleSpan;
  imported: boolean;
  /** A syntactically declared runtime value, without resolving imported modules. */
  runtime: boolean;
  typeOnly: boolean;
  shadows: number | null;
  references: TypeScriptBindingReference[];
}
export interface TypeScriptModuleScope {
  id: number;
  parentId: number | null;
}
export type TypeScriptImportBindingKind = "default" | "named" | "namespace";
export interface TypeScriptModuleImportBinding {
  imported: string;
  local: string;
  kind: TypeScriptImportBindingKind;
  typeOnly: boolean;
  bindingId: number;
  span: TypeScriptModuleSpan;
}
export interface TypeScriptModuleImport {
  specifier: string;
  typeOnly: boolean;
  span: TypeScriptModuleSpan;
  /** Empty for side-effect imports. */
  bindings: TypeScriptModuleImportBinding[];
}
export interface TypeScriptModuleExport {
  specifier: string | null;
  /** "*" for star or namespace re-exports; empty for defaults without a local binding or source-only exports. */
  local: string;
  /** Empty for source-only exports such as `export {} from "./dep"`. */
  exported: string;
  typeOnly: boolean;
  span: TypeScriptModuleSpan;
}
export type TypeScriptModuleLoadKind = "dynamicImport" | "require";
export interface TypeScriptModuleLoad {
  kind: TypeScriptModuleLoadKind;
  specifier: string;
  span: TypeScriptModuleSpan;
}
export type TypeScriptModuleDiagnosticKind =
  | "sourceError"
  | "parseError"
  | "semanticError"
  | "unsupported";
export interface TypeScriptModuleDiagnostic {
  kind: TypeScriptModuleDiagnosticKind;
  message: string;
  span: TypeScriptModuleSpan | null;
}
export interface TypeScriptModuleFacts {
  fileName: string;
  sourceFacts?: TypeScriptSourceFacts;
  /** False for source/read/parser errors and explicitly unsupported dynamic forms. */
  complete: boolean;
  imports: TypeScriptModuleImport[];
  exports: TypeScriptModuleExport[];
  bindings: TypeScriptModuleBinding[];
  scopes: TypeScriptModuleScope[];
  loads: TypeScriptModuleLoad[];
  diagnostics: TypeScriptModuleDiagnostic[];
}
export interface TypeScriptModulesReport {
  modules: TypeScriptModuleFacts[];
}

export interface TypeScriptNamedSource {
  fileName: string;
  text: string;
}
export interface TypeScriptSourceFacts {
  calls: TypeScriptSourceCall[];
  objects: TypeScriptSourceObject[];
  writes: TypeScriptSourceWrite[];
}
export interface TypeScriptSourceWrite {
  span: TypeScriptModuleSpan;
  bindingId: number;
}
export interface TypeScriptSourceCall {
  span: TypeScriptModuleSpan;
  callee: TypeScriptSourceExpression;
  /** Syntactic argument order, including spread slots. */
  arguments: TypeScriptSourceExpression[];
  initializerBindingId: number | null;
  /** True only when the call operator itself is `?.(` as in `fn?.()`. */
  optional: boolean;
  /**
   * True for direct optional calls (`fn?.()`) and calls an optional chain can skip,
   * including calls in guarded arguments and computed keys. A callback body
   * inherits no guard from the call that receives it.
   */
  mayBeSkipped: boolean;
}
export type TypeScriptSourceExpression = { span: TypeScriptModuleSpan } & (
  | { kind: "identifier"; name: string; bindingId: number | null }
  | {
      kind: "member";
      property: string | null;
      objectSpan: TypeScriptModuleSpan;
      objectBindingId: number | null;
    }
  | { kind: "object" }
  | { kind: "spread" }
  | { kind: "dynamic" }
);
export interface TypeScriptSourceObject {
  span: TypeScriptModuleSpan;
  properties: TypeScriptSourceProperty[];
  /** An unlisted key may be present. */
  unknownKeys: boolean;
}
export interface TypeScriptSourceProperty {
  span: TypeScriptModuleSpan;
  key: string | null;
  value: TypeScriptPropertyValue;
  /** This write is guaranteed to be last for its key. */
  effective: boolean;
}
export type TypeScriptPropertyValue =
  | { kind: "boolean"; value: boolean }
  | { kind: "string"; value: string }
  | { kind: "unknown" }
  | { kind: "spread" };
