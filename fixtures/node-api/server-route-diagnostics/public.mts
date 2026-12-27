import {
  serverRouteList,
  serverRouteEdges,
  serverRouteRelated,
  type GraphEdge,
  type ServerRoute,
  type ServerRouteDiagnostic,
  type ServerRouteListReport,
  type ServerRouteEdgesReport,
} from "../../../packages/no-mistakes/index.js";

const files = ["app/child.py"];
const routes: ServerRoute[] = await serverRouteList();
const edges: GraphEdge[] = await serverRouteEdges({ includeDiagnostics: false });
const related: GraphEdge[] = await serverRouteRelated({ files });
const listReport: ServerRouteListReport = await serverRouteList({ includeDiagnostics: true });
const edgesReport: ServerRouteEdgesReport = await serverRouteEdges({ includeDiagnostics: true });
const relatedReport: ServerRouteEdgesReport = await serverRouteRelated({
  files,
  includeDiagnostics: true,
});
const warnings: ServerRouteDiagnostic[] = listReport.diagnostics;
declare const includeDiagnostics: boolean;
const dynamic: ServerRoute[] | ServerRouteListReport = await serverRouteList({
  includeDiagnostics,
});
