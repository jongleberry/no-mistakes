import { Queue, Worker } from "glide-mq";
import { sweep } from "@fixture/maintenance";

export const queue = new Queue("maintenance");
queue.add("daily", {}, { ordering: { key: "cleanup", concurrency: 1 } });
queue.add("family", {}, { ordering: { key: "retention", concurrency: 1 } });

new Worker("maintenance", async job => {
  outer: switch (job.name) {
    case "daily":
      inner: {
        switch (job.data.kind) {
          default: break outer;
        }
      }
    case "family": return sweep();
  }
});

new Worker("maintenance", async job => {
  outer: switch (job.name) {
    case "daily":
      local: {
        break outer;
        break local;
      }
    case "family": return sweep();
  }
});
