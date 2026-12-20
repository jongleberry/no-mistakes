import { Queue, Worker } from "bullmq";
import { sweep } from "@fixture/maintenance";

export const queue = new Queue("maintenance");
export const aliasedQueue = queue;
aliasedQueue.add("daily", {}, { ordering: { key: "cleanup", concurrency: 1 } });
aliasedQueue.add("family", {}, { ordering: { key: "retention", concurrency: 1 } });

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
