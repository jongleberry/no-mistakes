export type TsConfigDiagnosticKind =
  | "ambiguous-ownership"
  | "unknown-types-version"
  | "invalid-config"
  | "invalid-extends"
  | "invalid-reference"
  | "unresolved-playwright-projects"
  | "playwright-navigation-limit"
  | "source-parse-error"
  | "unanalyzable-go-source"
  | "unreadable-source"
  | "unread-rust-include"
  | "unconfigured-language"
  | "unreadable-launch-folder"
  /** A runtime path leaves the traversal partial. No target is inferred. */
  | "computed-import"
  | "jsdoc-import"
  | "unplaced-rust-name"
  | "unproven-python-receiver"
  | "omitted-server-route"
  | "dotnet-msbuild-fallback"
  | "deleted-entrypoint"
  | "missing-traversal-root"
  | "swift-manifest-incomplete"
  | "swift-xcode-incomplete"
  /** A `projects.<name>.queues` glob selects no file. `config` names its file. */
  | "empty-queue-glob"
  | "unreadable-markdown"
  | "build-output-imports-skipped"
  | "incomplete-checkout"
  | "angular-config-unreadable";

export interface TsConfigDiagnostic {
  kind: TsConfigDiagnosticKind;
  config: string | null;
  file: string | null;
  line?: number;
  detail: string;
  candidates: string[];
}

export interface TsConfigProvenance {
  importer: string;
  config: string | null;
  forced: boolean;
}
