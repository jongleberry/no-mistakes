import { ClientKafka } from "@nestjs/microservices";

declare function Inject(token: string): PropertyDecorator;

export class OrdersInject {
  @Inject("KAFKA")
  private readonly client!: ClientKafka;

  place(o: unknown) {
    return this.client.send("order.injected", o);
  }
}
