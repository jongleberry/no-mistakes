export function listen(
  consumer: { subscribe: (input: Record<string, unknown>) => void },
  extra: Record<string, unknown>,
) {
  consumer.subscribe({
    topics: [
      "order.ext_base",
      "order.reexport",
      "order.instance",
      "order.factory",
      "order.untyped_param",
      "order.held_any",
      "order.safe_spread",
      "order.unsafe_spread",
      "order.quoted",
      "order.after_nested",
      "order.factory_spread",
      "order.orphan",
    ],
  });
  consumer.subscribe({ topics: ["order.sub_spread"], ...extra });
}
