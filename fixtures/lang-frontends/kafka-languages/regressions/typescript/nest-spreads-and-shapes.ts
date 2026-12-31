import { ClientProxyFactory, Transport } from "@nestjs/microservices";

export function spreadsAndShapes(
  producer: { send: (input: Record<string, unknown>) => unknown },
  consumer: { subscribe: (input: Record<string, unknown>) => unknown },
  extra: Record<string, unknown>,
  acks: number,
  flag: boolean,
) {
  producer.send({ topic: "order.safe_and", ...(acks && { acks }) });
  producer.send({ topic: "order.safe_cond", ...(flag ? { acks: 1 } : undefined) });
  producer.send({ topic: "order.unsafe_spread", ...extra });
  producer.send({ "topic": "order.quoted", messages: [] });
  producer.send({ messages: [{ value: "x" }], topic: "order.after_nested" });

  consumer.subscribe({ "topic": "order.sub_quoted", fromBeginning: true });
  consumer.subscribe({ meta: { group: "g" }, topics: ["order.sub_nested"] });
  consumer.subscribe({ topics: ["order.sub_unsafe"], ...extra });
  consumer.subscribe({ topics: ["order.sub_safe"], ...(acks && { fromBeginning: true }) });

  const tcpThenSpread = ClientProxyFactory.create({ transport: Transport.TCP, ...extra });
  tcpThenSpread.send("order.factory_tcp_spread", {});
  const kafkaThenSpread = ClientProxyFactory.create({ transport: Transport.KAFKA, ...extra });
  kafkaThenSpread.send("order.factory_kafka_spread", {});
  const spreadThenKafka = ClientProxyFactory.create({ ...extra, transport: Transport.KAFKA });
  spreadThenKafka.send("order.factory_spread_kafka", {});
  const spreadThenTcp = ClientProxyFactory.create({ ...extra, transport: Transport.TCP });
  spreadThenTcp.send("order.factory_spread_tcp", {});
  const kafkaSafeSpread = ClientProxyFactory.create({
    transport: Transport.KAFKA,
    ...(flag && { options: { ssl: true } }),
  });
  kafkaSafeSpread.send("order.factory_safe_spread", {});
}
