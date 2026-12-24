import { emailsQueue } from "./queues";

export function welcome(userId: string) {
  return emailsQueue.add("sendWelcome", { userId });
}
