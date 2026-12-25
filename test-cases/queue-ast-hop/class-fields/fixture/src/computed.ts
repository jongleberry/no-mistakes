// A computed write is a second source, so these fields have no single one.
import { Queue } from "bullmq";
import { heldQueue } from "./held-source";

export class ComputedName {
  private queue = new Queue("computed-name");

  swap() {
    this["queue"] = heldQueue;
  }

  async send() {
    await this.queue.add("computed-name", {});
  }
}

export class ComputedKey {
  private queue = new Queue("computed-key");

  set(key: string, value: unknown) {
    (this as Record<string, unknown>)[key] = value;
  }

  async send() {
    await this.queue.add("computed-key", {});
  }
}
