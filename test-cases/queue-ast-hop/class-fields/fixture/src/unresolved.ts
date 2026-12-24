import { InjectQueue } from "@nestjs/bullmq";
import { Queue } from "bullmq";

export class TwoWrites {
  private queue = new Queue("first");

  swap() {
    this.queue = new Queue("second");
  }

  async send() {
    await this.queue.add("one", {});
  }
}

export class ParameterProperty {
  constructor(private readonly queue: Queue<string>) {}

  async retry(id: string) {
    const job = await this.queue.getJob(id);
    if (await job?.isFailed()) await job.retry();
  }

  async send() {
    await this.queue.add("one", {});
  }
}

export class Injected {
  constructor(@InjectQueue("orders") private readonly queue: Queue) {}

  async send() {
    await this.queue.add("one", {});
  }
}

export class NeverConstructed {
  private queue!: Queue | undefined;

  async send() {
    await this.queue?.add("one", {}, { removeOnComplete: true, removeOnFail: true });
    await this.queue?.add("two", {}, { removeOnComplete: false, removeOnFail: true });
  }
}

export class Lazy {
  private queue;

  async send() {
    this.queue ??= new Queue("lazy");
    await this.queue.add("one", {});
  }
}
