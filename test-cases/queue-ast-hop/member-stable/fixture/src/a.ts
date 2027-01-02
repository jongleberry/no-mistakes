import { Queue, Worker } from "glide-mq";
export class J {
  static q = new Queue("mail", {});
  q = new Queue("mail", {});
}
export const o = { q: new Queue("mail", {}) };
export const mutable = new J();
export const replaced = new J();
new Worker("mail", async (job) => {
  if (job.name === "send") return true;
});
