import { emailsQueue } from "./queues";

export async function welcome(userId: string) {
  await emailsQueue.add("sendHello", { userId });
}
