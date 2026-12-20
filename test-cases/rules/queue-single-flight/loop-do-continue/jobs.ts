import { Queue, Worker } from "glide-mq";
import { sweepUnlabeled, sweepLabeled } from "@fixture/maintenance";

export const queue = new Queue("maintenance");
queue.add("daily", {}, { ordering: { key: "cleanup", concurrency: 1 } });
queue.add("family", {}, { ordering: { key: "retention", concurrency: 1 } });

new Worker("maintenance", async job => {
  outer: switch (job.name) {
    case "daily":
      do {
        if (job.data.skip) continue;
        else break outer;
      } while (job.data.more);
    case "family": return sweepUnlabeled();
  }
});

new Worker("maintenance", async job => {
  outer: switch (job.name) {
    case "daily":
      loop: do {
        for (const item of job.data.items) {
          if (item) continue loop;
        }
        break outer;
      } while (job.data.more);
    case "family": return sweepLabeled();
  }
});
