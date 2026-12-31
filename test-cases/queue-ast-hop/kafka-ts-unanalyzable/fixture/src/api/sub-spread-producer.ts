export function produceSubSpread(
  producer: { send: (input: Record<string, unknown>) => unknown },
) {
  producer.send({ topic: "order.sub_spread", messages: [] });
}
