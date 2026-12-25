import { emailsQueue } from "./queues";

export function welcomeEach(userIds: string[]) {
  return emailsQueue.addBulk(
    userIds.map((userId) => {
      return { name: "sendWelcome", data: { userId } };
    }),
  );
}
