import { retry } from "./retry";
declare function send(value: unknown): void;
declare const cond: boolean;
const existing = crypto.randomUUID();

retry(() => {
  const ids = { key: crypto.randomUUID() };
  send({ idempotencyKey: ids.key });
  send({ idempotencyKey: ids?.key });
  const alias = (ids as { key: string });
  const key = alias?.["key"];
  send({ idempotencyKey: key });
});
retry(() => {
  const ids = cond ? { key: crypto.randomUUID() } : undefined;
  send({ idempotencyKey: (ids?.key as string) });
});
retry(() => {
  const ids = { key: existing };
  send({ idempotencyKey: ids?.key });
});
