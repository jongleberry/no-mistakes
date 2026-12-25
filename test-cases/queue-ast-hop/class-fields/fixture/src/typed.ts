import type { Queue } from "bullmq";

export class TypeOnly {
  private queue: Queue | null = null;

  send() {
    return this.queue?.add("one", {});
  }
}

export class BareParameter {
  constructor(private readonly queue: Queue) {
    queue.add("bare", {});
  }
}
