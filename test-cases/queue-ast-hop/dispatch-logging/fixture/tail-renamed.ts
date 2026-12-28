import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-renamed");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-renamed", async (task) => {
  if (task.name === "send") return send(task.data);
  await task.log("skipped");
});
