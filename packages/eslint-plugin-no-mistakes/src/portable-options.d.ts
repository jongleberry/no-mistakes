export interface MetaChordOptions {
  registrationPackages?: string[];
}
export interface InteractionOptions extends MetaChordOptions {
  allowTags?: string[];
}
export interface AsyncOperationImport {
  source: string;
  name: string;
}
export interface AsyncOperationImportPattern {
  sourceSpecifierPatterns: string[];
  calleeNamePatterns: string[];
}
export interface TestNoAsyncToThrowOptions {
  asyncCallNamePatterns?: string[];
  asyncImports?: AsyncOperationImport[];
  asyncImportPatterns?: AsyncOperationImportPattern[];
}
export interface ModuleMockPreservingHelper {
  source: string;
  imported: string;
}
export interface NoLocaleLessDateFormatOptions {
  methods?: string[];
  constructors?: string[];
  allowUndefinedLocale?: boolean;
  unknownValues?: "ignore" | "finding";
}
export interface NoLocalhostEnvFallbackOptions {
  names?: string[];
  message?: string;
}
