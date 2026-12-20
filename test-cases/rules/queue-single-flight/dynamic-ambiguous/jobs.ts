import { Queue, Worker } from "glide-mq";
import { sweep } from "@fixture/maintenance";

export const queue = new Queue("maintenance");
queue.add("daily", {}, { ordering: { key: "cleanup", concurrency: 1 } });
queue.add("family", {}, { ordering: { key: `${family}`, concurrency: 1 } });

new Worker("maintenance", async job => {
  switch (job.name) {
    case "daily": return sweep();
  }
});

new Worker("maintenance", async job => {
  switch (job.name) {
    case "family": return sweep();
  }
});
