import { Queue, Worker } from "glide-mq";
import { sweep as clean } from "@fixture/maintenance";

export const queue = new Queue("maintenance");
queue.add("daily", {}, { ordering: { key: "cleanup", concurrency: 1 } });
queue.add("family", {}, { ordering: { key: "retention", concurrency: 1 } });

new Worker("maintenance", async job => {
  switch (job.name) {
    case "daily":
      skip: { break skip; }
      switch (job.data.mode) {
        case "skip": if (job.data.done) break;
        default: return other();
      }
      switch (job.data.kind) {
        case "skip": return;
      }
      switch (job.data.type) {
        default: job.log("continue");
      }
      try { return await other(); } catch { job.log("retry"); }
    case "family": return clean();
  }
});
