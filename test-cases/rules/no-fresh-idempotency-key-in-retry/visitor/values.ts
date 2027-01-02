import { retry } from "@sample/retry";
declare function send(value: unknown): void;
let last: string;
retry(() => send({ idempotencyKey: (last = crypto.randomUUID()) }));
retry(() => send({ idempotencyKey: (last, crypto.randomUUID()) }));
retry(() => send({ idempotencyKey: (crypto.randomUUID(), "fixed") }));
declare const rest: string[];
declare const order: object;
declare const field: string;
function helper({ key }) { send({ idempotencyKey: key }); }
retry(() => helper({ ...order, key: crypto.randomUUID() }));
retry(() => {
  const p = { ...order, key: crypto.randomUUID() };
  send({ idempotencyKey: p.key });
});
retry(() => {
  const { key } = { key: crypto.randomUUID(), [field]: "value" };
  send({ idempotencyKey: key });
});
retry(() => {
  const p = { get other() { return 1; }, key: crypto.randomUUID() };
  send({ idempotencyKey: p.key });
});
retry(() => {
  const p = [...rest, crypto.randomUUID()];
  send({ idempotencyKey: p[1] });
});
retry(() => {
  const [, key] = [, crypto.randomUUID()];
  send({ idempotencyKey: key });
});
function array([key]) { send({ idempotencyKey: key }); }
retry(() => array([crypto.randomUUID(), ...rest]));
import { run } from "@sample/retry";
run({ ...order, task: () => send({ idempotencyKey: crypto.randomUUID() }) });
retry(() => send({ ...order, idempotencyKey: crypto.randomUUID() }));
retry(() => send({ idempotencyKey: crypto.randomUUID(), ...order }));
retry(() => send({ idempotencyKey: crypto.randomUUID().replace(/-/g, "") }));
retry(() => send({ idempotencyKey: crypto.randomUUID().slice(1) }));
retry(() => send({ idempotencyKey: ({ ...order, key: crypto.randomUUID() }).key }));
retry(() => {
  const p = { [field]: "fixed", key: crypto.randomUUID() };
  send({ idempotencyKey: p[field] });
});
retry(() => {
  const { key = crypto.randomUUID() } = { ...order };
  send({ idempotencyKey: key });
});
retry(() => send({ idempotencyKey: crypto.randomUUID().replaceAll("-", "") }));
retry(() => send({ idempotencyKey: crypto.randomUUID().substring(0) }));
retry(() => send({ idempotencyKey: crypto.randomUUID().substr(0) }));
retry(() => send({ idempotencyKey: (last ??= crypto.randomUUID()) }));
retry(() => {
  const payload = { ...order, key: crypto.randomUUID() };
  send({ idempotencyKey: payload["key"] });
});
