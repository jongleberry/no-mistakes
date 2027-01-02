import { BaseOrders } from "./base-orders";

export class RemoteSub extends BaseOrders {
  place(o: unknown) {
    return this.client.send("order.ext_base", o);
  }
}
