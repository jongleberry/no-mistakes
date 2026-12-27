import { Worker } from "bullmq";
export function createWorker(name, processor) {
  return new Worker(name, processor);
}
export function enqueueMail(queue, job, data) {
  return queue.add(job, data);
}
createWorker(getName(), handler);
enqueueMail(getQueue(), getJob(), {});
