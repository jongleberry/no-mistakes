import { ModuleRef } from "@nestjs/core";
import { ClientKafka, ClientProxyFactory, Transport } from "@nestjs/microservices";

class Clients {
  kafka = new ClientKafka({});
}

export class Orders {
  constructor(private readonly moduleRef: ModuleRef) {}

  publish(key: string) {
    const deps = { kafka: new ClientKafka({}) };
    const clients = new Clients();
    this.moduleRef.get<ClientKafka>("KAFKA").send("orders.module", {});
    deps.kafka.send("orders.object", {});
    clients.kafka.send("orders.field", {});
    const proxy = ClientProxyFactory.create({ transport: Transport.TCP, [key]: Transport.KAFKA });
    proxy.send("orders.factory", {});
    const producer = new ClientKafka({});
    producer.send({ topic: "orders.send", [key]: "other" }, {});
    producer.send({ [key]: "other", topic: "orders.subscribe" }, {});
    producer.send("orders.list", {});
    const make = () => new ClientKafka({});
    const client = make();
    client.send("orders.local", {});
  }
}
