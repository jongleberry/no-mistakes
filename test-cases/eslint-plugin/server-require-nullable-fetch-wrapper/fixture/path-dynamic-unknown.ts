import * as api from "./server-api";

export async function getThing(method: string, id: string): Promise<string> {
  return api[method](`/api/v1/things/${id}`);
}
export async function getThings(method: string): Promise<string[]> {
  return api[method]("/api/v1/things");
}
