import {
  ClientKafka,
  ClientProxy,
  ClientProxyFactory,
  Transport,
} from "@nestjs/microservices";

export class BaseOrders {
  constructor(protected readonly client: ClientKafka) {}
}

export class InheritedOrders extends BaseOrders {
  place(o: unknown) {
    return this.client.send("order.inherited", o);
  }
}

export class OnInitOrders {
  private client!: ClientProxy;

  onModuleInit() {
    this.client = ClientProxyFactory.create({ transport: Transport.KAFKA });
  }

  place(o: unknown) {
    return this.client.send("order.on_init", o);
  }
}

export class WidenedOrders {
  constructor(private readonly client: ClientKafka) {}

  place(o: unknown) {
    (this.client as ClientProxy).send("order.as_proxy", o);
    (this.client satisfies { send(p: string, d: unknown): unknown }).send(
      "order.satisfies",
      o,
    );
    (<ClientProxy>this.client).send("order.angle_proxy", o);
    let proxy: ClientProxy;
    proxy = this.client;
    proxy.send("order.reassigned", o);
  }
}
