import seen, * as stores from "./seen";
import * as queues from "./queues";

export class NoQueue {
  private byDefault = seen;
  private byMember = stores.cache;
  private fromQueues = queues.seen;

  note(id: string) {
    this.byDefault.add(id);
    this.byMember.add(id);
    this.fromQueues.add(id);
  }
}

export function shadowed(queues: { invoices: Set<string> }) {
  return class {
    private local = queues.invoices;
    note(id: string) {
      this.local.add(id);
    }
  };
}
