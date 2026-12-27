import { Worker } from "bullmq";

export function start(name, processor) {
  return new Worker(name, processor);
}

export function send(queue, job) {
  return queue.add(job, {});
}

export function mixed(queue, job) {
  return queue.add(job, {});
}

export function exposed(queue, job) {
  return queue.add(job, {});
}
