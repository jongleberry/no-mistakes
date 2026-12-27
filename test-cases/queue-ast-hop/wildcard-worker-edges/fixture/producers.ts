import { firstQueue, missingQueue, mixedQueue, secondQueue } from "./queues";

export async function produce() {
  await firstQueue.add("first-job", {});
  await secondQueue.add("second-job", {});
  await mixedQueue.add("known-job", {});
  await mixedQueue.add("fallback-job", {});
  await missingQueue.add("missing-job", {});
}
