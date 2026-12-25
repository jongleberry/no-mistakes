import { sweepSessions } from "@shop/cleanup";
import { Queue, Worker } from "glide-mq";
import { DAILY, HOURLY } from "./legacy/case-names";

export const sessionQueue = new Queue("sessions");

export async function schedule() {
  await sessionQueue.add("daily", {}, { attempts: 1, ordering: { key: "daily" } });
  await sessionQueue.add("hourly", {}, { attempts: 1, ordering: { key: "hourly" } });
}

export const worker = new Worker("sessions", async (job) => {
  switch (job.name) {
    case DAILY:
    case HOURLY:
      return sweepSessions();
  }
});
