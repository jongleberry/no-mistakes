import emailsQueue from "./queues";

export async function cleanEmails() {
  await emailsQueue.add("cleanup", {});
}
