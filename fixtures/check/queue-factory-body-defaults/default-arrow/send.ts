import { createQueue } from "./barrel";

const mail = createQueue("mail");
export async function send() {
  await mail.add("welcome", {});
}
