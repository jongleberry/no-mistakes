import { Queue, Worker } from "bullmq";

const queue = new Queue("else-spread");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-spread", async (job) => {
  if (job.name === "send") return handle(job.data);
  else {
    return save({ ...job.data });
  }
});
