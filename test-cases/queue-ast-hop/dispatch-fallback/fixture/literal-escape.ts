import { Queue, Worker } from "bullmq";

const queue = new Queue("literal-escape");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("literal-escape", async (job) => {
  if (job.name === "send-email") return send(job.data);
  dispatch(job);
});
