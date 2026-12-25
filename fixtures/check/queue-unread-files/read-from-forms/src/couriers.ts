import courierQueue from "./courier-default";

export class Couriers {
  private readonly queue = courierQueue;

  book(id: string) {
    return this.queue.add("book", { id });
  }
}
