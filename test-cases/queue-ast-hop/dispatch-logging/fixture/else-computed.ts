import { Queue, Worker } from "bullmq";

const queue = new Queue("else-computed");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-computed", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    ctx["logger"]["log"](job.name);
  }
});
