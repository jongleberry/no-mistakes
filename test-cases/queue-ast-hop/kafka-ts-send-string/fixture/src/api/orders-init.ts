import {
  ClientProxy,
  ClientProxyFactory,
  Transport,
} from "@nestjs/microservices";

export class OnInitOrders {
  private client!: ClientProxy;

  onModuleInit() {
    this.client = ClientProxyFactory.create({ transport: Transport.KAFKA });
  }

  place(o: unknown) {
    return this.client.send("order.on_init", o);
  }
}
