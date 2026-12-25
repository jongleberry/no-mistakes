import { sweepTenants } from "@shop/cleanup";
import { Queue, Worker } from "glide-mq";
import { DAILY, HOURLY } from "./legacy/job-names";

export const tenantQueue = new Queue("tenants");

export async function schedule() {
  await tenantQueue.add(DAILY, {}, { attempts: 1, ordering: { key: "daily" } });
  await tenantQueue.add(HOURLY, {}, { attempts: 1, ordering: { key: "hourly" } });
}

export const worker = new Worker("tenants", async (job) => {
  switch (job.name) {
    case "daily":
    case "hourly":
      return sweepTenants();
  }
});
