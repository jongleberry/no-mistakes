export type PaginationUnverifiedLengthScope = "bindings" | "properties";

export interface PaginationUnverifiedLengthTarget {
  name: string;
  scope: PaginationUnverifiedLengthScope;
}

export type PaginationUnverifiedLength = string | PaginationUnverifiedLengthTarget;

export interface PaginationNoExactLimitHasNextOptions {
  names?: string[];
  bounds?: string[];
  rowProperties?: string[];
  literalFetchSizes?: boolean;
  checkUnverifiedBindings?: string[];
  checkUnverifiedLengths?: boolean | PaginationUnverifiedLength[];
}
