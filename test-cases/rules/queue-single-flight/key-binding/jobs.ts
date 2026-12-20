import { Queue, Worker } from "glide-mq";
import { enqueueJob } from "@fixture/queues";
import { sweep, prune } from "@fixture/maintenance";

let key = "cleanup";
export const queue = new Queue("maintenance");

export function enqueueFamily() {
  const key = "retention";
  queue.add("family", {}, { ordering: { key, concurrency: 1 } });
}
queue.add("daily", {}, { ordering: { key, concurrency: 1 } });

export function enqueueWeekly() {
  enqueueJob(queue, "weekly", { ordering: { key: alias, concurrency: 1 } });
}
const base = "cleanup";
const alias = base;
enqueueJob(queue, "monthly", { ordering: { key: "retention", concurrency: 1 } });

new Worker("maintenance", async job => {
  switch (job.name) {
    case "daily": return sweep();
    case "family": return sweep();
    case "weekly": return prune();
    case "monthly": return prune();
  }
});
