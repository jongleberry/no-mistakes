import { orders } from "./queues";

export async function send(id: string) {
  await orders.add("ship", { id });
  await orders.add("cancel", { id });
}
