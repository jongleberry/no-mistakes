import { Queue, Worker } from "glide-mq";
import { sweepWhile, sweepFor, sweepForIn, sweepForOf } from "@fixture/maintenance";

export const queue = new Queue("maintenance");
queue.add("daily", {}, { ordering: { key: "cleanup", concurrency: 1 } });
queue.add("family", {}, { ordering: { key: "retention", concurrency: 1 } });

new Worker("maintenance", async job => {
  outer: switch (job.name) {
    case "daily":
      local: {
        while (job.data.pending) {
          break local;
        }
        return;
      }
    case "family": return sweepWhile();
  }
});

new Worker("maintenance", async job => {
  outer: switch (job.name) {
    case "daily":
      local: {
        for (let i = 0; i < job.data.limit; i++) {
          break local;
        }
        return;
      }
    case "family": return sweepFor();
  }
});

new Worker("maintenance", async job => {
  outer: switch (job.name) {
    case "daily":
      local: {
        for (const key in job.data.record) {
          break local;
        }
        return;
      }
    case "family": return sweepForIn();
  }
});

new Worker("maintenance", async job => {
  outer: switch (job.name) {
    case "daily":
      local: {
        for (const item of job.data.items) {
          break local;
        }
        return;
      }
    case "family": return sweepForOf();
  }
});
