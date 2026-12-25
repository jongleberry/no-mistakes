import { emailsQueue } from "./queues";

export function welcomeAll(userIds: string[]) {
  return emailsQueue.addBulk(userIds.map((userId) => ({ name: "sendWelcome", data: { userId } })));
}
