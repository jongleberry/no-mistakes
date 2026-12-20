import { Queue, Worker } from "glide-mq";
import { sweep } from "@fixture/maintenance";

export const queue = new Queue("maintenance");
queue.add("daily", {}, { ordering: { key: "cleanup", concurrency: 1 } });
queue.add("family", {}, { ordering: { key: "retention", concurrency: 1 } });

new Worker("maintenance", async job => {
  outer: switch (job.name) {
    case "daily":
      do {
        break outer;
      } while (false);
    case "family": return sweep();
  }
});

new Worker("maintenance", async job => {
  outer: switch (job.name) {
    case "daily":
      local: {
        while (job.data.pending) {
          break;
        }
        return;
      }
    case "family": return sweep();
  }
});

new Worker("maintenance", async job => {
  outer: switch (job.name) {
    case "daily":
      do {
        for (const item of job.data.items) {
          if (item) continue;
        }
        break outer;
      } while (job.data.more);
    case "family": return sweep();
  }
});
