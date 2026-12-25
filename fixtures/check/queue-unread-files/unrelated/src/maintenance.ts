import { sweep } from "@shop/cleanup";
import { Queue, Worker } from "glide-mq";

export const maintenanceQueue = new Queue("maintenance");

export async function schedule(tenant: string) {
  await maintenanceQueue.add("daily", {}, { attempts: 1, ordering: { key: "daily" } });
  await maintenanceQueue.add("tenant", { tenant }, { attempts: 1, ordering: { key: "tenant" } });
}

export const worker = new Worker("maintenance", async (job) => {
  switch (job.name) {
    case "daily":
      return sweep();
    case "tenant":
      return sweep();
  }
});
