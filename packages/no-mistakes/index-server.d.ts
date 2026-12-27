import type {
  GraphEdge,
  ProjectOptions,
  ServerContractsOptions,
  ServerContractsReport,
  ServerRoute,
  ServerRouteDiagnosticsOptions,
  ServerRouteEdgesOptions,
  ServerRouteListOptions,
  ServerRouteRelatedOptions,
  ServerRoutesReport,
  WithInvocationOptions,
  WithInvocationResult,
} from "./types";

export interface ServerRouteDiagnostic {
  severity: "warning";
  file: string;
  line: number;
  message: string;
}

export interface ServerRouteListReport {
  routes: ServerRoute[];
  diagnostics: ServerRouteDiagnostic[];
}

export interface ServerRouteEdgesReport {
  edges: GraphEdge[];
  diagnostics: ServerRouteDiagnostic[];
}

export function serverRoutes(
  options?: WithInvocationOptions<ProjectOptions>,
): Promise<WithInvocationResult<ServerRoutesReport>>;
export function serverRouteList(
  options: WithInvocationOptions<ServerRouteListOptions & { includeDiagnostics: true }>,
): Promise<WithInvocationResult<ServerRouteListReport>>;
export function serverRouteList(
  options?: WithInvocationOptions<ServerRouteListOptions & { includeDiagnostics?: false }>,
): Promise<ServerRoute[]>;
export function serverRouteList(
  options?: WithInvocationOptions<ServerRouteListOptions & ServerRouteDiagnosticsOptions>,
): Promise<ServerRoute[] | WithInvocationResult<ServerRouteListReport>>;
export function serverRouteEdges(
  options: WithInvocationOptions<ServerRouteEdgesOptions & { includeDiagnostics: true }>,
): Promise<WithInvocationResult<ServerRouteEdgesReport>>;
export function serverRouteEdges(
  options?: WithInvocationOptions<ServerRouteEdgesOptions & { includeDiagnostics?: false }>,
): Promise<GraphEdge[]>;
export function serverRouteEdges(
  options?: WithInvocationOptions<ServerRouteEdgesOptions & ServerRouteDiagnosticsOptions>,
): Promise<GraphEdge[] | WithInvocationResult<ServerRouteEdgesReport>>;
export function serverRouteRelated(
  options: WithInvocationOptions<ServerRouteRelatedOptions & { includeDiagnostics: true }>,
): Promise<WithInvocationResult<ServerRouteEdgesReport>>;
export function serverRouteRelated(
  options: WithInvocationOptions<ServerRouteRelatedOptions & { includeDiagnostics?: false }>,
): Promise<GraphEdge[]>;
export function serverRouteRelated(
  options: WithInvocationOptions<ServerRouteRelatedOptions & ServerRouteDiagnosticsOptions>,
): Promise<GraphEdge[] | WithInvocationResult<ServerRouteEdgesReport>>;
export function serverContracts(
  options?: WithInvocationOptions<ServerContractsOptions>,
): Promise<WithInvocationResult<ServerContractsReport>>;
