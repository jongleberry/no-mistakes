import { Worker } from "bullmq";
import { register as start, submit, run as configured } from "./wrappers";

export function dynamic(queue, job, name, handler) {
  start(handler, name);
  submit(job, queue);
}

function run(name, handler) {
  return new Worker(name, handler);
}
configured(name, handler);
