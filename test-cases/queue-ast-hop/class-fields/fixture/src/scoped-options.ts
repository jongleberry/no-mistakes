// Each pair uses one local name for two different values.
import { Queue } from "bullmq";

export class BoundedOptions {
  private readonly queue: Queue;

  constructor() {
    const options = { defaultJobOptions: { removeOnComplete: true, removeOnFail: true } };
    this.queue = new Queue("options-bounded", options);
  }

  async send() {
    await this.queue.add("options-bounded", {});
  }
}

export class UnboundedOptions {
  private readonly queue: Queue;

  constructor() {
    const options = { defaultJobOptions: { removeOnComplete: false, removeOnFail: true } };
    this.queue = new Queue("options-unbounded", options);
  }

  async send() {
    await this.queue.add("options-unbounded", {});
  }
}

export class BoundedBase {
  private readonly queue: Queue;

  constructor() {
    const base = new Queue("base-bounded", {
      defaultJobOptions: { removeOnComplete: true, removeOnFail: true },
    });
    this.queue = base;
  }

  async send() {
    await this.queue.add("base-bounded", {});
  }
}

export class UnboundedBase {
  private readonly queue: Queue;

  constructor() {
    const base = new Queue("base-unbounded");
    this.queue = base;
  }

  async send() {
    await this.queue.add("base-unbounded", {});
  }
}
