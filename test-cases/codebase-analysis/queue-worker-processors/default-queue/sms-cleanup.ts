import { smsQueue } from "./queues";

export async function cleanTexts() {
  await smsQueue.add("cleanup", {});
}
