import stockQueue from "./stock-default";

export class Recount {
  private readonly queue = stockQueue;

  start(id: string) {
    return this.queue.add("recount", { id });
  }
}
