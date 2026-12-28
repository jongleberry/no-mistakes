import { Queue, Worker } from "bullmq";
function log(data) {
  return save(data);
}

const queue = new Queue("tail-application");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-application", async (job) => {
  if (job.name === "send") return send(job.data);
  log(job.data);
});
