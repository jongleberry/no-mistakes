import { createWorker, mail } from "./factory";

createWorker("mail", async job => {
  if (job.name === "known") return;
});
mail.add("other", {});
mail.add("known", {});
