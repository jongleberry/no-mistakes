export interface SymbolExport {
  name: string;
  kind: string;
  line: number;
  reExport?: {
    source: string;
    imported: string;
    resolved?: string;
    /** A wildcard re-export whose individual names are not listed. */
    namesNotListed?: true;
  };
}

export interface SymbolImport {
  source: string;
  imported: string;
  local: string;
  line: number;
  typeOnly: boolean;
  resolved?: string;
}

export interface SymbolFile {
  path: string;
  exports?: SymbolExport[];
  imports?: SymbolImport[];
}

export interface SymbolsResult {
  roots: string[];
  files: SymbolFile[];
  unanalyzed?: import("./signature-impact-types").UnanalyzedFile[];
}

export type {
  UnanalyzedFile,
  SignatureImpactCaller,
  SignatureImpactLocation,
  SignatureImpactResult,
  SignatureImpactTest,
  SignatureImpactWarning,
} from "./signature-impact-types";
