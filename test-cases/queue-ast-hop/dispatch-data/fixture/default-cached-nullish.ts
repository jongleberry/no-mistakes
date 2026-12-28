import { Queue, Worker } from "bullmq";

const queue = new Queue("default-cached-nullish");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-cached-nullish", async (job) => {
  switch (job.name) {
    case "send":
      return handle(job.data);
    default: {
      return job.data.cached ?? save(job.data);
    }
  }
});
