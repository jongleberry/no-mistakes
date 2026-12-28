import { Queue, Worker } from "bullmq";

const queue = new Queue("default-guard-call");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-guard-call", async (job) => {
  switch (job.name) {
    case "send":
      return handle(job.data);
    default: {
      return save(job.data) && job.data.ready;
    }
  }
});
