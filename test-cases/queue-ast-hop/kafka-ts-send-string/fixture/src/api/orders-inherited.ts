import { ClientKafka } from "@nestjs/microservices";

class BaseOrders {
  constructor(protected readonly client: ClientKafka) {}
}

export class InheritedOrders extends BaseOrders {
  place(o: unknown) {
    return this.client.send("order.inherited", o);
  }
}
