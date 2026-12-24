import { compact, sweep } from "@shop/cleanup";
import { Queue, Worker } from "glide-mq";
import { purge } from "./storage";

export const maintenanceQueue = new Queue("maintenance");

export async function schedule(tenant: string) {
  await maintenanceQueue.add("daily", {}, { attempts: 1, ordering: { key: "daily" } });
  await maintenanceQueue.add("tenant", { tenant }, { attempts: 1, ordering: { key: "tenant" } });
  await maintenanceQueue.add("compact", {}, { attempts: 1, ordering: { key: "compact" } });
  await maintenanceQueue.add("recompact", {}, { attempts: 1, ordering: { key: "compact" } });
  await maintenanceQueue.add("purge", {}, { attempts: 1, ordering: { key: "purge" } });
}

export const worker = new Worker("maintenance", async (job) => {
  switch (job.name) {
    case "daily":
      return sweep();
    case "tenant":
      return sweep();
    case "compact":
      return compact();
    case "recompact":
      return compact();
    case "purge":
      return purge();
  }
});
