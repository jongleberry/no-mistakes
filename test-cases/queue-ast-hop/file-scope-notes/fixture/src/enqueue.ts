import type { Queue } from "bullmq";

export function enqueueConfigured(queue: Queue, name: string) {
  return queue.add(name, {}, { attempts: 3 });
}
