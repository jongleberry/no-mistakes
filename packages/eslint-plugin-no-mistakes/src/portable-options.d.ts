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
export interface TestNoAsyncToThrowOptions {
  asyncImports?: AsyncOperationImport[];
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
