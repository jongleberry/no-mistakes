import { serverApi } from "./client";

export async function getDynamic(baseUrl: string, id: string) {
  await serverApi.get(`${baseUrl}/v1/unlinked`);
  await serverApi.get(`/${id}`);
}
