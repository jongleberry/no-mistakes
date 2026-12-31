import {
  ClientKafka,
  ClientKafka as KafkaAlias,
  ClientProxyFactory,
  Transport,
} from "@nestjs/microservices";
import * as ms from "@nestjs/microservices";

type OrderBus = ClientKafka | null;
class CustomKafka extends ClientKafka {}
declare function Inject(token: string): PropertyDecorator & ParameterDecorator;
declare function getAny(): unknown;

export class OrdersService {
  @Inject("KAFKA")
  private readonly injected!: ClientKafka;

  #priv: KafkaAlias;
  private assigned: ClientKafka;
  private maybe: OrderBus = null;
  private factory = ClientProxyFactory.create({ transport: Transport.KAFKA });
  private nsField = new ms.ClientKafka({});

  constructor(private readonly client: ClientKafka, raw: KafkaAlias) {
    this.#priv = raw;
    this.assigned = raw;
  }

  place(o: unknown) {
    const alias = this.client;
    const localNew = new ClientKafka({});
    const localCustom = new CustomKafka({});
    const localCast = getAny() as ClientKafka;
    alias.send("order.alias", o);
    localNew.send("order.local_new", o);
    localCustom.send("order.subclass", o);
    localCast.send("order.cast", o);
    this.injected.send("order.inject", o);
    this.#priv.send("order.private_field", o);
    this.assigned.send("order.assigned", o);
    this.maybe?.send("order.optional", o);
    this.maybe!.send("order.non_null", o);
    this.factory.send("order.factory", o);
    this.nsField.send("order.ns_field", o);
    return this.client.send("order.ctor", o);
  }
}

export function sendWithParam(bus: ms.ClientKafka, o: unknown) {
  return bus.send("order.param", o);
}

export function sendWithKafkaJs(
  producer: { send: (input: { topic: string; messages: unknown[] }) => unknown },
  consumer: { subscribe: (input: { topic?: string; topics?: string[] }) => unknown },
) {
  producer.send({ topic: "order.kafkajs", messages: [] });
  consumer.subscribe({ topic: "order.sub_obj" });
  consumer.subscribe({ topics: ["order.sub_arr"] });
}
