import { smsQueue } from "./queues";

export function scheduleSmsCleanup() {
  smsQueue.add("cleanup", {});
}
