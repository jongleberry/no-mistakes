import { Queue, Worker } from "bullmq";

const queue = new Queue("default-result");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-result", async (job) => {
  switch (job.name) {
    case "send":
      return handle(job.data);
    default: {
      const r = await save(job.data);
      return r;
    }
  }
});
