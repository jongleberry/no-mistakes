import { ClientKafka, ClientProxy } from "@nestjs/microservices";

export class WidenedOrders {
  constructor(private readonly client: ClientKafka) {}

  place(o: unknown) {
    (this.client as ClientProxy).send("order.as_proxy", o);
    (this.client satisfies { send(p: string, d: unknown): unknown }).send(
      "order.satisfies",
      o,
    );
  }
}
