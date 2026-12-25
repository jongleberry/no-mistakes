export async function getBracesLiteral(): Promise<string> {
  return serverApi.get("/api/v1/{id}");
}
export async function getPlaceholder(id: string): Promise<string> {
  return serverApi.get(`/api/v2/${id}`);
}
