export async function getThings(): Promise<string[]> {
  return serverApi.get<string[]>("/api/v1/things");
}
export async function getThing(id: string): Promise<string> {
  return serverApi.get<string>(`/api/v1/things/${id}`);
}
