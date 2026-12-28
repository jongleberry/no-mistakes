import { Queue, Worker } from "bullmq";

const queue = new Queue("default-metadata");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-metadata", async (job) => {
  switch (job.name) {
    case "send":
      return handle(job.data);
    default: {
      console.log(job.name, job.id);
    }
  }
});
