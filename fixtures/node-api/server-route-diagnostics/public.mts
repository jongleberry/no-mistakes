import {
  collectDiagnostics,
  type ServerRouteListOptions,
  type ServerRouteEdgesOptions,
  type ServerRouteRelatedOptions,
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

declare const listOptions: ServerRouteListOptions;
declare const edgeOptions: ServerRouteEdgesOptions;
declare const relatedOptions: ServerRouteRelatedOptions;
const typedList: ServerRoute[] = await serverRouteList(listOptions);
const typedEdges: GraphEdge[] = await serverRouteEdges(edgeOptions);
const typedRelated: GraphEdge[] = await serverRouteRelated(relatedOptions);
const collectedList: ServerRoute[] = (await collectDiagnostics("serverRouteList", { root: "." }))
  .result;
const collectedEdges: GraphEdge[] = (await collectDiagnostics("serverRouteEdges", edgeOptions))
  .result;
const collectedRelated: GraphEdge[] = (
  await collectDiagnostics("serverRouteRelated", relatedOptions)
).result;
const collectedReport: ServerRouteListReport = (
  await collectDiagnostics("serverRouteList", { includeDiagnostics: true })
).result;
const collectedEdgeReport: ServerRouteEdgesReport = (
  await collectDiagnostics("serverRouteEdges", { includeDiagnostics: true })
).result;
const collectedRelatedReport: ServerRouteEdgesReport = (
  await collectDiagnostics("serverRouteRelated", { files, includeDiagnostics: true })
).result;
