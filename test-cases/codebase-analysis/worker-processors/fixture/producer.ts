import { emailsQueue, smsQueue as texts } from "./queues";

export function signup(userId: string) {
  emailsQueue.add("sendWelcome", { userId });
  texts.add("sendCode", { userId });
}
