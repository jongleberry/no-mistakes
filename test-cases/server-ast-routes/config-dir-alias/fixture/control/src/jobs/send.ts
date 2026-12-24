import { mail } from "@x/jobs/queue";

export async function send() {
  await mail.add("welcome", {});
}
