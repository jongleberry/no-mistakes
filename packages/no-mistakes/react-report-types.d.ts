import type { QueryIncompleteFile } from "./query-types";
import type { ReactAnalyzeOptions, ReactCheckOptions } from "./project-option-types";

/** Options accepted by `reactAnalyze()` or `reactCheck()`. */
export type ReactReportOptions = ReactAnalyzeOptions | ReactCheckOptions;

export interface ReactAnalyzeReport {
  components: ReactComponentFacts[];
  /** Files that could not be read or parsed, so their components are missing. */
  incompleteFiles: QueryIncompleteFile[];
}

export interface ReactCheckReport {
  findings: ReactViolation[];
  /** Files that could not be read or parsed, so they were not checked. */
  incompleteFiles: QueryIncompleteFile[];
}

export interface ReactComponentFacts {
  name: string;
  file: string;
  environment: "server" | "client" | "shared" | "unknown";
  hasState: boolean;
  hasProps: boolean;
  passesProps: boolean;
  usesMemo: boolean;
  usesContextProvider: boolean;
  usesSuspense: boolean;
  fetches: ReactFetchCall[];
  dependencies: string[];
  children: ReactComponentRef[];
  inheritedFromChildren?: ReactAggregatedFacts;
}

export interface ReactFetchCall {
  file: string;
  exportedName: string | null;
  shape: string | null;
}

export interface ReactComponentRef {
  name: string;
  file: string;
}

export interface ReactAggregatedFacts {
  hasState: boolean;
  hasProps: boolean;
  passesProps: boolean;
  usesMemo: boolean;
  usesContextProvider: boolean;
  usesSuspense: boolean;
  hasFetch: boolean;
  /** Files below the component that could not be read. Omitted when there are none. */
  incompleteFiles?: QueryIncompleteFile[];
}

export interface ReactViolation {
  component: string;
  file: string;
  rule: string;
  detail: string | null;
}

export interface ReactCallsite {
  file: string;
  line: number;
  component: string;
  props: string[];
  hasSpread: boolean;
}

export interface ReactUsagesReport {
  /** Direct render fetches accompany props for a single resolved component. */
  target: { file: string; symbol?: string; fetches?: ReactFetchCall[] };
  callsites: ReactCallsite[];
  /** Story files importing the target. Omitted when `props`/`tests`-only `include`. */
  stories?: string[];
  /** Test files importing the target. */
  tests?: string[];
  /** Exported prop type/interface names declared in the target file. */
  propTypes?: string[];
  /**
   * Files that could not be read or parsed, so their callsites are missing,
   * and gaps in relevant loaders or target fetch facts (`missing-facts`). Omitted when empty.
   */
  incompleteFiles?: QueryIncompleteFile[];
}
