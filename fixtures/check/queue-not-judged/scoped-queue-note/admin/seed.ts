import { cleanupQueue, ordersQueue } from "../src/queues";

export async function seed() {
  await ordersQueue.add("place", {});
  await cleanupQueue.add("prune", {});
}
