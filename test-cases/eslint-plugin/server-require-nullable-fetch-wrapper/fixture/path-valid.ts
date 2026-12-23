const LIST = "/api/v1/things";

export async function getThings(): Promise<string[]> {
  return serverApi.get<string[]>("/api/v1/things");
}
export async function getThingsPage(page: number): Promise<string[]> {
  return serverApi.get(`/api/v1/things?page=${page}`);
}
export async function getThingsFromConstant(): Promise<string[]> {
  return serverApi.get(LIST);
}
export async function getThingsWithSlash(): Promise<string[]> {
  return serverApi.get("/api/v1/things/");
}
export async function getThingsWithSuffix(query: string): Promise<string[]> {
  return serverApi.get(`/api/v1/things${query}`);
}
export async function getChildren(id: string): Promise<string[]> {
  return serverApi.get(`/api/v1/things/${id}/children`);
}
export async function getLiteralBraces(): Promise<string> {
  return serverApi.get("/api/v1/things/{}");
}
export async function getRoot(): Promise<string> {
  return serverApi.get("/");
}
export async function getThing(id: string): Promise<string> {
  return nullableEntity(serverApi.get(`/api/v1/things/${id}`));
}
