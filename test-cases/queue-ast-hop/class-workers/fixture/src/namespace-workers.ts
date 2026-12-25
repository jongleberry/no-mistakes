import * as bullmq from "bullmq";
import { Queue, Worker } from "bullmq";

export class NamespaceProducers {
  private first = new Queue("first-queue");
  private second = new Queue("second-queue");

  send() {
    this.first.add("one", {});
    this.first.add("one-missed", {});
    this.second.add("two", {});
    this.second.add("two-missed", {});
  }
}

async function handleFirst(job: { name: string }) {
  if (job.name === "one") return true;
}

async function handleSecond(job: { name: string }) {
  if (job.name === "two") return true;
}

export const first = new bullmq.Worker("first-queue", handleFirst);
export const second = new Worker("second-queue", handleSecond);
