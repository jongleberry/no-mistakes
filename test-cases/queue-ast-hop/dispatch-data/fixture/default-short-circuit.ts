import { Queue, Worker } from "bullmq";

const queue = new Queue("default-short-circuit");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-short-circuit", async (job) => {
  switch (job.name) {
    case "send":
      return handle(job.data);
    default: {
      return enabled && save(job.data);
    }
  }
});
