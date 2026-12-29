import type { ServerRouteDiagnostic } from "./index-server";

export interface ServerContractsReport {
  routes: ServerRouteContract[];
  diagnostics: ServerRouteDiagnostic[];
  clientRefs: ServerContractClientRef[];
  mismatches: ServerContractMismatch[];
  unjudged?: ServerContractUnjudged[];
}

export interface ServerRouteContract {
  file: string;
  line: number;
  method: string;
  route: string;
  /** Includes keys read in negated guards and local Hono createMiddleware callbacks. */
  queryParams: string[];
}

export interface ServerContractClientRef {
  file: string;
  line: number;
  route: string;
  queryParams: string[];
  matchedRoute?: string | null;
}

export interface ServerContractMismatch {
  file: string;
  line: number;
  route: string;
  matchedRoute: string;
  missingParams: string[];
}

export interface ServerContractUnjudged {
  file: string;
  line: number;
  route: string;
  queryParams: string[];
  reason: string;
}
