// The processor of the class worker is declared before the class, and it hands
// its job on, so the worker may handle names that are not listed here.
import { Queue, Worker } from "bullmq";
import { dispatch } from "./client";

const reports = new Queue("reports");

const run = async (job: { name: string }) => {
  if (job.name === "daily") return;
  await dispatch(job);
};

export class ReportWorker extends Worker {
  constructor() {
    super("reports", run);
  }
}

export async function send() {
  await reports.add("weekly", {});
}
