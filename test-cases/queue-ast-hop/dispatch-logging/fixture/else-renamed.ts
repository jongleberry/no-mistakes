import { Queue, Worker } from "bullmq";

const queue = new Queue("else-renamed");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-renamed", async (task) => {
  if (task.name === "send") return send(task.data);
  else {
    await task.log("skipped");
  }
});
