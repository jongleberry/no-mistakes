import { Queue, Worker } from "bullmq";

const queue = new Queue("default-if-guard");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-if-guard", async (job) => {
  switch (job.name) {
    case "send":
      return handle(job.data);
    default: {
      if (job.data.dryRun) await save(job.data);
    }
  }
});
