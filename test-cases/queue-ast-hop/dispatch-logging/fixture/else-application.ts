import { Queue, Worker } from "bullmq";
function log(data) {
  return save(data);
}

const queue = new Queue("else-application");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-application", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    log(job.data);
  }
});
