const FEATURED = "/api/v1/things/featured";

export async function getThing(id: string): Promise<string> {
  return serverApi.get<string>(`/api/v1/things/${id}`);
}
export async function getThingWithQuery(id: string, page: number): Promise<string> {
  return serverApi.get(`/api/v1/things/${id}?page=${page}`);
}
export async function getThingWithSlash(id: string): Promise<string> {
  return serverApi.get(`/api/v1/things/${id}/`);
}
export async function getThingByConcatenation(id: string): Promise<string> {
  return serverApi.get("/api/v1/things/" + id);
}
export async function getThingByNextId(id: number): Promise<string> {
  return serverApi.get("/api/v1/things/" + (id + 1));
}
export async function getFeatured(): Promise<string> {
  return serverApi.get(FEATURED);
}
export async function getForwarded(id: string): Promise<string> {
  return serverApi.get.call(serverApi, `/api/v1/things/${id}` as const);
}
