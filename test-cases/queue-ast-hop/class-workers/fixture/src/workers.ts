import { Processor, WorkerHost } from "@nestjs/bullmq";
import { Queue } from "bullmq";
import { Processor as Other } from "other-package";
import { Worker } from "node:worker_threads";

@Other("foreign-processor")
export class ForeignProcessor {
  async process() {
    return true;
  }
}

export class ForeignWorker extends Worker {
  constructor() {
    super("foreign-worker");
  }
}

@Processor("dispatched")
export class Dispatched extends WorkerHost {
  async process(job: { name: string }) {
    if (job.name === "handled") return true;
  }
}

@Processor("repeated")
export class Repeated extends WorkerHost {
  private queue = new Queue("repeated");

  async process(job: { name: string; id: string }) {
    if (job.name === "again") {
      await this.queue.add("again", {}, { deduplication: { id: job.id } });
    }
  }
}

@Processor("injected")
export class Injected extends WorkerHost {
  async process(job: { name: string }) {
    if (job.name === "sent") return true;
    if (job.name === "never-sent") return false;
  }
}
