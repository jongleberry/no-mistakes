import { Queue } from "bullmq";

export class Aliases {
  private queue = new Queue("aliases");

  constant() {
    const alias = this.queue;
    alias.add("const-alias", {});
  }

  kept() {
    let alias = this.queue;
    alias.add("never-reassigned", {});
  }

  written() {
    let alias = this.queue;
    alias.name = "other";
    alias.add("property-written", {});
  }

  replaced(other: Set<string>) {
    let alias: any = this.queue;
    alias = other;
    alias.add("reassigned", {});
  }
}

let first = new Queue("first");
first = new Queue("second");

export class Held {
  private queue = first;

  send() {
    this.queue.add("reassigned-source", {});
  }
}
