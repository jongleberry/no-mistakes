export function listen(
  consumer: { subscribe: (input: { topics: string[] }) => void },
) {
  consumer.subscribe({
    topics: [
      "order.ext_base",
      "order.reexport",
      "order.instance",
      "order.factory",
      "order.orphan",
    ],
  });
}
