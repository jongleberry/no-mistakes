import { Queue, Worker } from "bullmq";
function log(data) {
  return save(data);
}

const queue = new Queue("default-application");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-application", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      log(job.data);
  }
});
