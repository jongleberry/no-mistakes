// The processor is an option, and it is declared before the workers that run it.
// `Worker` comes from a client object; the type import makes the name known.
import { Queue } from "bullmq";
import type { Worker } from "bullmq";
import { client, observe } from "./client";

const queue = new Queue("harness");
queue.add("check", {});

export function start(options: {
  processor: (job: { name: string }) => Promise<void>;
  workers?: number;
}) {
  const { Worker } = client;
  const { processor, workers = 1 } = options;
  const run = (job: { name: string }) =>
    observe(Promise.resolve().then(() => processor(job)));
  const started: unknown[] = [];
  for (let index = 0; index < workers; index += 1) {
    started.push(new Worker("harness", run));
  }
  return started;
}
