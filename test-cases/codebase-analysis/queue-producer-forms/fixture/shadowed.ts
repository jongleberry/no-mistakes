import { emailsQueue } from "./queues";

export const queueName = emailsQueue.name;

export function remember(emailsQueue: Set<string>) {
  emailsQueue.add("sendWelcome");
}
