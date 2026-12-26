import { createQueue } from "./create-queue";
import { shared } from "./shared";

const bounded = { removeOnComplete: true, removeOnFail: 100 };
const made = createQueue(process.env.MAIL_QUEUE!, { defaultJobOptions: bounded });
const named = createQueue("named", { defaultJobOptions: bounded });

export async function send(id: string) {
  await made.add("clean", { id });
  await named.add("clean", { id });
  await shared.add("clean", { id }, bounded);
}
