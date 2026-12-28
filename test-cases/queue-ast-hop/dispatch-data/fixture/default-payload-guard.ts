import { Queue, Worker } from "bullmq";

const queue = new Queue("default-payload-guard");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-payload-guard", async (job) => {
  switch (job.name) {
    case "send":
      return handle(job.data);
    default: {
      return job.data.dryRun && save(job.data);
    }
  }
});
