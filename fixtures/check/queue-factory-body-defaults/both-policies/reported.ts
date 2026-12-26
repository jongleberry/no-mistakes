import { createQueue } from "./create-queue";
import { shared } from "./shared";

const made = createQueue(process.env.MAIL_QUEUE!);
const named = createQueue("named-bare");

export async function send(id: string) {
  await made.add("required option", { id });
  await shared.add("required option", { id });
  await named.add("retention only", { id });
}
