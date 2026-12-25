import { emailsQueue } from "./queues";

export async function sendWelcome() {
  await emailsQueue.add("sendWelcome", {});
}
