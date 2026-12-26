import * as jobs from "./create-worker";
import { Queue, Worker } from "bullmq";

const first = new Queue("factory-first");
const second = new Queue("factory-second");

export function send() {
  first.add("one", {});
  second.add("two", {});
}

async function handleFirst(job: { name: string }) {
  if (job.name === "one") return true;
}

async function handleSecond(job: { name: string }) {
  if (job.name === "two") return true;
}

export const a = jobs.createWorker("factory-first", handleFirst);
export const b = new Worker("factory-second", handleSecond);
