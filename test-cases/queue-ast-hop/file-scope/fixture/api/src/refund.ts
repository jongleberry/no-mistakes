import { orders } from "./queues";

export async function refund(id: string) {
  await orders.add("refund", { id });
}
