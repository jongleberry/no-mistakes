import { createMergedQueue, createQueue } from "./create-queue";
import { QUEUES } from "./queues";

const mail = createQueue(QUEUES.mail);
const knownMail = createQueue("known-mail");
const merged = createMergedQueue(QUEUES.mail);

export async function send() {
  await mail.add("welcome", {});
  await knownMail.add("welcome", {});
  await merged.add("welcome", {});
}
