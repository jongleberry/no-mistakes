import { Queue, Worker } from "bullmq";

const queue = new Queue("default-cached-or");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-cached-or", async (job) => {
  switch (job.name) {
    case "send":
      return handle(job.data);
    default: {
      return job.data.cached || save(job.data);
    }
  }
});
