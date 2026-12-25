import { Processor, WorkerHost } from "@nestjs/bullmq";
import { Queue, Worker } from "bullmq";

export class Producers {
  private field = new Queue("field-held");

  send() {
    this.field.add("field-job", {});
  }
}

export abstract class BaseWorker extends Worker {
  constructor(name: string) {
    super(name, async (job) => job.data);
  }
}

@Processor(process.env.QUEUE_NAME as string)
export class Configured extends WorkerHost {
  async process() {
    return true;
  }
}
