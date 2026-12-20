import { Queue, Worker } from "glide-mq";
import { sweep as clean } from "@fixture/maintenance";
import { sweep } from "@fixture/other";

export const queue = new Queue("maintenance");
queue.add("daily", {}, { ordering: { key: "cleanup", concurrency: 1 } });
queue.add("family", {}, { ordering: { key: "retention", concurrency: 1 } });
queue.add("other", {}, { ordering: { key: "other", concurrency: 1 } });

new Worker("maintenance", async job => {
  switch (job.name) {
    case "daily": return clean();
  }
});

new Worker("maintenance", async job => {
  switch (job.name) {
    case "family": return clean();
    case "other": return sweep();
  }
});
