export async function getThings(): Promise<string[]> {
  return serverApi.get("/api/v1/things");
}
export async function getPrefixed(base: string): Promise<string[]> {
  return serverApi.get(`${base}/things`);
}
export async function getLiteralBraces(): Promise<string> {
  return serverApi.get("/api/v1/things/{}");
}
export async function getForwarded(): Promise<string> {
  return serverApi.get.call(null, "/api/v1/things");
}
export async function getApplied(): Promise<string> {
  return serverApi.get.apply(null, ["/api/v1/things"]);
}
