import { meteredQueue } from "./queues";

export function scheduleMeteredCleanup() {
  meteredQueue.add("cleanup", {});
}
