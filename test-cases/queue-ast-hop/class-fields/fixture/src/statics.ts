import { Queue } from "bullmq";
import { enqueueConfigured } from "./helpers";

export class Statics {
  static queue = new Queue("static-field");

  static send() {
    return this.queue.add("static", {});
  }
}

export class BothNames {
  #queue = new Queue("private-side");
  queue = new Set<string>();

  send() {
    this.queue.add("quiet");
    return this.#queue.add("reported", {});
  }
}

export class LocalAlias {
  private readonly source = new Queue("local-alias");

  send() {
    const queue = this.source;
    return queue.add("one", {});
  }

  configured() {
    return enqueueConfigured(this.source, "one", { jobId: "c:d" });
  }
}
