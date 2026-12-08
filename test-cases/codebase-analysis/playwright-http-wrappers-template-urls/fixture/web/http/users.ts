import { serverApi } from "./client";

export async function getUser(id: string) {
  return serverApi.get(`/v1/users/${id}`);
}
