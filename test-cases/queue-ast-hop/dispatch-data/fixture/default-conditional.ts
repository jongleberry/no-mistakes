import { Queue, Worker } from "bullmq";

const queue = new Queue("default-conditional");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-conditional", async (job) => {
  switch (job.name) {
    case "send":
      return handle(job.data);
    default: {
      if (enabled) return save(job.data);
    }
  }
});
