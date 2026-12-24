import { emailsQueue } from "./queues";

export function scheduleCleanup() {
  emailsQueue.add("cleanup", {});
}
