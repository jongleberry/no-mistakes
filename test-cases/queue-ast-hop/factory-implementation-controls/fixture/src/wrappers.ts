import { Worker } from "bullmq";

export const register = (process, key) => new Worker(key, process);
export const submit = function (task, target) {
  if (task) {
    const target = getOtherQueue();
    target.add(task, {});
  }
  schedule(() => target.add(task, {}));
  return target.add(task, {}, { deduplication: { id: "a", mode: "debounce", ttl: 1000 } });
};

export function run(name, handler) {
  new Worker(name, getOtherProcessor());
  return new Worker(name, handler);
}

export function send(queue, job) {
  job = changeJob(job);
  return queue.add(job, {});
}

export const label = "mail";
