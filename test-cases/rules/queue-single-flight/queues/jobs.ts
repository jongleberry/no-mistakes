import { Queue, Worker } from "glide-mq";
import { sweep as clean } from "@fixture/maintenance";

export const queue = new Queue("maintenance");
queue.add("daily", {}, { ordering: { key: "cleanup", concurrency: 1 } });
export const other = new Queue("second");
other.add("family", {}, { ordering: { key: "cleanup", concurrency: 1 } });

new Worker("maintenance", async job => {
  switch (job.name) {
    case "daily": return clean();
  }
});

new Worker("second", async job => {
  switch (job.name) {
    case "family": return clean();
  }
});
