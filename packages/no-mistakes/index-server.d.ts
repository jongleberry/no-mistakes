import type {
  GraphEdge,
  ProjectOptions,
  ServerContractsOptions,
  ServerContractsReport,
  ServerRoute,
  ServerRouteEdgesOptions,
  ServerRouteListOptions,
  ServerRouteRelatedOptions,
  ServerRoutesReport,
  WithInvocationOptions,
  WithInvocationResult,
} from "./types";

export function serverRoutes(
  options?: WithInvocationOptions<ProjectOptions>,
): Promise<WithInvocationResult<ServerRoutesReport>>;
export function serverRouteList(
  options?: WithInvocationOptions<ServerRouteListOptions>,
): Promise<ServerRoute[]>;
export function serverRouteEdges(
  options?: WithInvocationOptions<ServerRouteEdgesOptions>,
): Promise<GraphEdge[]>;
export function serverRouteRelated(
  options: WithInvocationOptions<ServerRouteRelatedOptions>,
): Promise<GraphEdge[]>;
export function serverContracts(
  options?: WithInvocationOptions<ServerContractsOptions>,
): Promise<WithInvocationResult<ServerContractsReport>>;
