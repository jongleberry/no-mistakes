import { Queue, Worker } from "glide-mq";
import { sweep } from "@fixture/maintenance";

export const queue = new Queue("maintenance");
queue.add("daily", {}, { ordering: { key: "cleanup", concurrency: 1 } });
queue.add("family", {}, { ordering: { key: "retention", concurrency: 1 } });

new Worker("maintenance", async job => {
  outer: switch (job.name) {
    case "daily":
      local: {
        switch (job.data.kind) {
          case "skip": break local;
          default: break;
        }
        return;
      }
    case "family": return sweep();
  }
});
