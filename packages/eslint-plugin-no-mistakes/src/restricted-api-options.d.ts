export interface RestrictedApiTarget {
  source?: string;
  importedNamePattern?: string;
  callNamePattern?: string;
  discardedResultOnly?: boolean;
  referenceNamePattern?: string;
  declarationNamePattern?: string;
  propertyNamePattern?: string;
  destructureNamePattern?: string;
  constructNamePattern?: string;
  constructArgumentCount?: number;
  message?: string;
  /** Report every static import and `export ... from` declaration from `source`. */
  allImportDeclarations?: boolean;
  /** Also match subpaths of `source`, such as `pkg/sub` for `pkg`. */
  includeSubpaths?: boolean;
}

export interface RestrictedApiUsageOptions {
  includeTypeImports?: boolean;
  targets: RestrictedApiTarget[];
}
