import { Queue, Worker } from "bullmq";
import { sweep as clean } from "@fixture/maintenance";

export const queue = new Queue("maintenance");
queue.add("daily", {}, { ordering: { key: "cleanup", concurrency: 1 } });
queue.add("family", {}, { ordering: { key: "retention", concurrency: 1 } });

new Worker("maintenance", async job => {
  switch (job.name) {
    case "daily":
      job.log("skip");
      break;
    default: return clean();
  }
});

new Worker("maintenance", async job => {
  switch (job.name) {
    case "family": return clean();
  }
});

new Worker("maintenance", async job => {
  if (job.name === "daily") return;
  return clean();
});

new Worker("maintenance", async job => {
  switch (job.name) {
    case "daily": {
      if (job.data.skip) return;
      else break;
    }
    default: return clean();
  }
});
