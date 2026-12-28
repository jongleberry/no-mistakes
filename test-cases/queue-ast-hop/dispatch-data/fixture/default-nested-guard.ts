import { Queue, Worker } from "bullmq";

const queue = new Queue("default-nested-guard");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-nested-guard", async (job) => {
  switch (job.name) {
    case "send":
      return handle(job.data);
    default: {
      return { saved: job.data.dryRun && save(job.data) };
    }
  }
});
