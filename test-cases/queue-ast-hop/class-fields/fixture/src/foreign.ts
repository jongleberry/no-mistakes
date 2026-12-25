import { Queue } from "./local-queue";

export class ForeignQueue {
  private readonly queue = new Queue();
  private typed: Queue;

  send() {
    return Promise.all([this.queue.add("one", {}), this.typed.add("two", {})]);
  }
}
