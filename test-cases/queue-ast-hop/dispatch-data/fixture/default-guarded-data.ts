import { Queue, Worker } from "bullmq";

const queue = new Queue("default-guarded-data");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-guarded-data", async (job) => {
  switch (job.name) {
    case "send":
      return handle(job.data);
    default: {
      return job.data.ready && job.data.value;
    }
  }
});
