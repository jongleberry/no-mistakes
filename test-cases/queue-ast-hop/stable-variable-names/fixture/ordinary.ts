import { Queue, Worker } from "bullmq";
var queueName = "ordinary";
let jobName = "ordinary-send";
const queue = new Queue(queueName, {});
queue.add(jobName, {});
new Worker(queueName, async (job) => {
  if (job.name === jobName) return 1;
});
