import { Queue, Worker } from "glide-mq";
import sweep from "./sweep-default";

export const exportQueue = new Queue("exports");

export async function schedule() {
  await exportQueue.add("daily", {}, { attempts: 1, ordering: { key: "daily" } });
  await exportQueue.add("hourly", {}, { attempts: 1, ordering: { key: "hourly" } });
}

export const worker = new Worker("exports", async (job) => {
  switch (job.name) {
    case "daily":
    case "hourly":
      return sweep();
  }
});
