import { ClientKafka } from "@nestjs/microservices";

export class OrdersCtor {
  constructor(private readonly client: ClientKafka) {}

  place(o: unknown) {
    return this.client.send("order.nest", o);
  }
}
