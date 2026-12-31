import { ClientProxy, ClientProxyFactory, ClientTCP, Transport } from "@nestjs/microservices";
import type { FastifyReply } from "fastify";
import { BaseOrders } from "./base-orders";
import { ClientKafka } from "./kafka-barrel";
import { createKafka, kafkaClient, kafkaMod } from "./kafka-instance";

export class RemoteSub extends BaseOrders {
  private res!: { send(body: string): unknown };

  place(o: unknown) {
    this.res.send("not.kafka");
    return this.client.send("order.ext_base", o);
  }
}

export class ReexportedClient {
  constructor(private readonly client: ClientKafka) {}

  place(o: unknown) {
    return this.client.send("order.reexport", o);
  }
}

export function importedClients(o: unknown, reply: FastifyReply) {
  reply.status(401).send("Unauthorized");
  kafkaClient.send("order.instance", o);
  const c = createKafka();
  c.send("order.factory", o);
  kafkaMod.client.send("order.ns_instance", o);
  kafkaMod.createClient().send("order.ns_factory", o);
}

export class UntypedProxy {
  constructor(
    private readonly proxy: ClientProxy,
    private readonly tcp: ClientTCP,
  ) {}

  place(o: unknown) {
    this.tcp.send("tcp.ignored", o);
    const tcpFactory = ClientProxyFactory.create({ transport: Transport.TCP });
    tcpFactory.send("tcp.factory_ignored", o);
    return this.proxy.send("order.proxy", o);
  }
}
