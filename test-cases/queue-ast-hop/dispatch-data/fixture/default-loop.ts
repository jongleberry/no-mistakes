import { Queue, Worker } from "bullmq";

const queue = new Queue("default-loop");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-loop", async (job) => {
  switch (job.name) {
    case "send":
      return handle(job.data);
    default: {
      for (const x of job.data.items) await save(x);
    }
  }
});
