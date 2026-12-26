import { Queue } from "bullmq";
const jobs = new Queue("jobs");
export async function send() {
  await jobs.add("ship", {}, { jobId: "a:b" });
  await jobs.add("cancel", {});
}
