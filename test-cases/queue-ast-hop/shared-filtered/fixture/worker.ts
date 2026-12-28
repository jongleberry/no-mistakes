import { Queue, Worker } from "bullmq";
function handle(job) {
  if (job.name === "one") return first(job.data);
  if (job.name === "two") return second(job.data);
}
const a = new Queue("a");
const b = new Queue("b");
a.add("one", {});
b.add("two", {});
new Worker("a", handle);
new Worker("b", handle);
