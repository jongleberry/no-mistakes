import { Queue, Worker } from "glide-mq";
import { sweep } from "@fixture/maintenance";

export const queue = new Queue("maintenance");
queue.add("daily", {}, { ordering: { key: "cleanup", concurrency: 1 } });

export function enqueueFamily(family: string) {
  const retention = `retention:${family}`;
  const key = retention;
  queue.add("family", {}, { ordering: { key, concurrency: 1 } });
}

new Worker("maintenance", async job => {
  switch (job.name) {
    case "daily": return sweep();
    case "family": return sweep();
  }
});
