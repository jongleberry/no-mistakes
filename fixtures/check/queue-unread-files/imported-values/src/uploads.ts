import { Queue, Worker } from "glide-mq";
import { sweepUploads } from "./legacy/sweeps";

export const uploadQueue = new Queue("uploads");

export async function schedule() {
  await uploadQueue.add("daily", {}, { attempts: 1, ordering: { key: "daily" } });
  await uploadQueue.add("hourly", {}, { attempts: 1, ordering: { key: "hourly" } });
}

export const worker = new Worker("uploads", async (job) => {
  switch (job.name) {
    case "daily":
    case "hourly":
      return sweepUploads();
  }
});
