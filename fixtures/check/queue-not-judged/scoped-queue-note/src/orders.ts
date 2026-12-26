import { ordersQueue } from "./queues";

export async function placeOrder() {
  await ordersQueue.add("place", {});
  await ordersQueue.add("retry", {});
  await ordersQueue.add("explicit", {}, { attempts: 3 });
}
