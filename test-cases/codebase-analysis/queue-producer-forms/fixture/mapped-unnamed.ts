import { emailsQueue } from "./queues";

export function mirror(jobs: { kind: string; userId: string }[]) {
  emailsQueue.addBulk(jobs.map((job) => ({ data: { name: "sendWelcome", userId: job.userId } })));
  return emailsQueue.addBulk(jobs.map((job) => ({ name: job.kind, data: job })));
}
