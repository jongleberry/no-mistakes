import { serverApi } from "./client";

export async function getOrder(id: string) {
  return serverApi.get(`/v1/orders/${id}`);
}
