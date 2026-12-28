import { Queue, Worker } from "bullmq";

const queue = new Queue("default-renamed");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-renamed", async (task) => {
  switch (task.name) {
    case "send":
      return send(task.data);
    default:
      await task.log("skipped");
  }
});
