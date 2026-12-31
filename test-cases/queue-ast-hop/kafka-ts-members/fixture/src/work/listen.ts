export function listen(consumer: { subscribe(options: object): void }, key: string) {
  consumer.subscribe({
    topics: ["orders.module", "orders.object", "orders.field", "orders.factory", "orders.send"],
  });
  consumer.subscribe({ topic: "orders.subscribe", [key]: "other" });
  consumer.subscribe({ topics: ["orders.list"], [key]: ["other"] });
  consumer.subscribe({ topic: "orders.local" });
}
