import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-computed");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-computed", async (job) => {
  if (job.name === "send") return send(job.data);
  ctx["logger"]["log"](job.name);
});
