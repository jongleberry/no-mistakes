import { Queue, Worker } from "bullmq";
function log(data) {
  return save(data);
}

const queue = new Queue("before-application");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-application", async (job) => {
  log(job.data);
  if (job.name === "send") return send(job.data);
});
