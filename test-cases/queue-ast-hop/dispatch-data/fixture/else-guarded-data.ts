import { Queue, Worker } from "bullmq";

const queue = new Queue("else-guarded-data");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-guarded-data", async (job) => {
  if (job.name === "send") return handle(job.data);
  else {
    return job.data.ready && job.data.value;
  }
});
