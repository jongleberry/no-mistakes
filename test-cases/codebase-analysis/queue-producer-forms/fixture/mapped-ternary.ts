import { emailsQueue } from "./queues";

export function greet(users: { id: string; returning: boolean }[]) {
  return emailsQueue.addBulk(
    users.map((user) =>
      user.returning
        ? { name: "sendReminder", data: { userId: user.id } }
        : { name: "sendWelcome", data: { userId: user.id } },
    ),
  );
}
