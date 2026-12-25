import * as db from "./db";
import * as queues from "./queues";

export async function ship(id: string) {
  await db.parcels.insert({ id });
  await queues.parcels.add("ship", { id });
}
