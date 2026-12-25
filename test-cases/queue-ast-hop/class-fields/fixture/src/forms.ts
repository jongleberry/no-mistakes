import { FlowProducer, Queue } from "bullmq";

const shared = new Queue("alias-target");

export class Constructed {
  private readonly queue: Queue;

  constructor() {
    this.queue = new Queue("constructed");
  }

  async send(items: string[]) {
    await this.queue.add("one", {});
    await this.queue.addBulk(items.map((id) => ({ name: "many", data: { id } })));
    await this.queue.upsertJobScheduler("nightly", { every: 1000 });
  }

  async replay() {
    const failed = await this.queue.getFailed();
    await Promise.all(failed.map((job) => this.queue.add("one", job.data)));
  }
}

export class PrivateName {
  #queue = new Queue("private-name");

  async send() {
    await this.#queue.add("one", {});
  }

  async retry(id: string) {
    const job = await this.#queue.getJob(id);
    if (await job?.isFailed()) await job.retry();
  }
}

export class MethodFirst {
  private queue: Queue;

  async send() {
    await this.queue?.add("optional", {});
    await this.queue!.add("asserted", {});
    await (this.queue as Queue).add("cast", {});
  }

  constructor() {
    this.queue = new Queue(LATE_NAME);
  }
}

export class Aliased {
  private readonly queue = shared;

  send() {
    return Promise.resolve().then(() => this.queue.add("arrow", {}));
  }
}

export class Flows {
  private readonly flow = new FlowProducer();

  async send() {
    await this.flow.add({ name: "parent", queueName: "constructed", data: {} });
  }
}

export class JobIds {
  private readonly queue = new Queue("job-ids");

  async send() {
    await this.queue.add("one", {}, { jobId: "a:b", removeOnComplete: true, removeOnFail: true });
  }
}

const LATE_NAME = "late-name";
