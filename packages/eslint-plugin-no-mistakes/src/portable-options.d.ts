export interface MetaChordOptions {
  registrationPackages?: string[];
}
export interface AsyncOperationImport {
  source: string;
  name: string;
}
export interface TestNoAsyncToThrowOptions {
  asyncImports?: AsyncOperationImport[];
}
