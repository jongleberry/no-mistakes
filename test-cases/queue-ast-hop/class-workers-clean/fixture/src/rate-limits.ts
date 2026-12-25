import { Processor, WorkerHost } from "@nestjs/bullmq";
import { Queue, RateLimitError } from "bullmq";

export class MailProducers {
  private single = new Queue("single");
  private mixed = new Queue("mixed");

  send() {
    this.single.add("only-job", {});
    this.mixed.add("first", {});
    this.mixed.add("second", {});
  }
}

@Processor("single")
export class SingleJob extends WorkerHost {
  async process(job: { name: string }) {
    if (job.name === "only-job") throw new RateLimitError();
  }
}

@Processor("mixed")
export class LimitOutsideProcess extends WorkerHost {
  async process(job: { name: string }) {
    if (job.name === "first") return true;
    if (job.name === "second") return false;
  }

  limited() {
    throw new RateLimitError();
  }
}
