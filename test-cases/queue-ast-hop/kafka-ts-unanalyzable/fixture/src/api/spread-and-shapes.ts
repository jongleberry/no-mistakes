import { ClientProxyFactory, Transport } from "@nestjs/microservices";

export function sendShapes(
  producer: { send: (input: Record<string, unknown>) => unknown },
  extra: Record<string, unknown>,
  acks: number,
) {
  producer.send({ topic: "order.safe_spread", ...(acks && { acks }) });
  producer.send({ topic: "order.unsafe_spread", ...extra });
  producer.send({ "topic": "order.quoted", messages: [] });
  producer.send({ messages: [{ value: "x" }], topic: "order.after_nested" });
  const factory = ClientProxyFactory.create({ transport: Transport.TCP, ...extra });
  factory.send("order.factory_spread", {});
}
