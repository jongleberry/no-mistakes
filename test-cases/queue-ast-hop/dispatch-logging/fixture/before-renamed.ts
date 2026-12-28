import { Queue, Worker } from "bullmq";

const queue = new Queue("before-renamed");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-renamed", async (task) => {
  await task.log("skipped");
  if (task.name === "send") return send(task.data);
});
