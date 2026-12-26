import { mailQueue } from "./queues";

export function enqueueDigest(userId: string) {
  return mailQueue.add("sendDigest", { userId });
}
