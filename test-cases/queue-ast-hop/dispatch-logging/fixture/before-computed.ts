import { Queue, Worker } from "bullmq";

const queue = new Queue("before-computed");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-computed", async (job) => {
  ctx["logger"]["log"](job.name);
  if (job.name === "send") return send(job.data);
});
