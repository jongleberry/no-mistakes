import { messagesQueue } from "./queues";

export async function sendCode() {
  await messagesQueue.add("sendCode", {});
}
