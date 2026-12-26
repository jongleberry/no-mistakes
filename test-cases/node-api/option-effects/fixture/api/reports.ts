import { Queue, Worker } from "bullmq";

export const reports = new Queue("reports");
export const startReport = (month: string) => reports.add("monthly", { month });

new Worker("reports", async (job) => {
  if (job.name === "monthly") return job.data.month;
});
