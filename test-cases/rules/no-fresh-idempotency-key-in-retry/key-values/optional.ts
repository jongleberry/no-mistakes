import { retry } from "./retry";
declare function send(value: unknown): void;
declare const cond: boolean;
const existing = crypto.randomUUID();
const stableProducer = () => existing;

retry(() => {
  const ids = { key: crypto.randomUUID() };
  send({ idempotencyKey: ids.key });
  send({ idempotencyKey: ids?.key });
  send({ idempotencyKey: ids?.key! });
  send({ idempotencyKey: ids?.["key"]! });
  const alias = (ids as { key?: string });
  const key = alias?.["key"];
  send({ idempotencyKey: key });
  const asserted = ((alias?.["key"]!) as string) satisfies string;
  send({ idempotencyKey: asserted });
  send({ idempotencyKey: ((ids satisfies { key?: string })?.key! as string) });
});
retry(() => {
  const ids = cond ? { key: crypto.randomUUID() } : undefined;
  send({ idempotencyKey: (ids?.key as string) });
  send({ idempotencyKey: (ids?.key! satisfies string) });
});
retry(() => {
  const make = crypto?.randomUUID!;
  send({ idempotencyKey: make() });
  send({ idempotencyKey: make?.()! });
  send({ idempotencyKey: ((crypto?.randomUUID?.()!) as string) satisfies string });
  const optionalRead = (crypto?.["randomUUID"]! as () => string);
  send({ idempotencyKey: optionalRead?.()! });
});
retry(() => {
  const ids = { key: existing };
  send({ idempotencyKey: ids?.key });
  send({ idempotencyKey: ids?.key! });
  send({ idempotencyKey: ((ids?.["key"]!) as string) satisfies string });
  send({ idempotencyKey: stableProducer?.()! });
});
