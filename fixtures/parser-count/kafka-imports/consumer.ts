export function listen(consumer: any) {
  consumer.subscribe({ topic: "orders" });
}
