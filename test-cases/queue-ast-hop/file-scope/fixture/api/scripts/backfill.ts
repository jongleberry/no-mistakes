import { orders } from "../src/queues";

export async function backfill(id: string) {
  await orders.add("ship", { id }, { jobId: "backfill:ship" });
  await orders.add("backfill", { id });
}
