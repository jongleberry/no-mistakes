import { Queue, Worker } from "bullmq";

const queue = new Queue("default-optional");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-optional", async (job) => {
  switch (job.name) {
    case "send":
      return handle(job.data);
    default: {
      return save?.(job.data);
    }
  }
});
