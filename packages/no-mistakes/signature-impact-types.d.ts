export interface SignatureImpactLocation {
  file: string;
  symbol: string;
  line: number;
  kind: string;
}

export interface SignatureImpactCaller {
  file: string;
  possible?: true;
  symbol?: string;
  depth: number;
  via: string[];
}

export interface SignatureImpactTest {
  file: string;
  depth: number;
  via: string[];
}

export interface UnanalyzedFile {
  file: string;
  reason: string;
}

export interface SignatureImpactWarning {
  type: string;
  message: string;
}

export interface SignatureImpactResult {
  ambiguous?: boolean;
  candidates?: RustSymbolCandidate[];
  roots: string[];
  symbol: string;
  definition: SignatureImpactLocation;
  exports: SignatureImpactLocation[];
  productionCallers: SignatureImpactCaller[];
  testCallers: SignatureImpactCaller[];
  /** Additional import paths at risk if the export changes, omitted when empty. */
  affectedImports?: string[];
  suggestedTests: SignatureImpactTest[];
  warnings: SignatureImpactWarning[];
  unanalyzed: UnanalyzedFile[];
}

export interface RustSymbolReference {
  file: string;
  line: number;
  uncertain: boolean;
}

export interface RustSymbolCandidate {
  symbol: string;
  line: number;
  kind: string;
  references: RustSymbolReference[];
}
