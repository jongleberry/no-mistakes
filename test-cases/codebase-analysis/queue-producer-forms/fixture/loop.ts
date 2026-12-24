import { emailsQueue } from "./queues";

export function enqueueAll(userIds: string[]) {
  for (const userId of userIds) {
    emailsQueue.add("sendWelcome", { userId });
  }
}
