import { createWorker, enqueueMail } from "./factory";
import { mailQueue } from "./queue";

createWorker("pastebin-mail", async (job) => {
  if (job.name === "welcome") return;
});

export function produce() {
  return enqueueMail(mailQueue, "welcome", { id: 1 });
}
