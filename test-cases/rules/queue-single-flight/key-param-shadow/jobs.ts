import { Queue, Worker } from "glide-mq";
import { sweep } from "@fixture/maintenance";

const key = "first";
export const queue = new Queue("maintenance");
queue.add("daily", {}, { ordering: { key: "shared", concurrency: 1 } });

export function enqueueFamily(key: string) {
  queue.add("family", {}, { ordering: { key, concurrency: 1 } });
}

new Worker("maintenance", async job => {
  switch (job.name) {
    case "daily": return sweep();
    case "family": return sweep();
  }
});
