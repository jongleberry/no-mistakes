import { retry } from "./retry";
declare function send(value: unknown): void;
declare const cond: boolean;
const existing = crypto.randomUUID();

retry(() => {
  const { a, ...rest } = { a: 1, idempotencyKey: crypto.randomUUID() };
  send({ idempotencyKey: rest.idempotencyKey });
});
retry(() => {
  const source = { a: 1, key: cond ? existing : crypto.randomUUID() };
  const { a, ...rest } = (source as typeof source);
  const alias = rest;
  send({ idempotencyKey: alias.key });
});
retry(() => {
  const { a, ...rest } = { a: 1, idempotencyKey: existing };
  send({ idempotencyKey: rest.idempotencyKey });
});
retry(() => {
  const { trace, ...rest } = { trace: crypto.randomUUID(), key: existing };
  send({ idempotencyKey: rest.key });
});
function forward({ a, ...rest }: { a: number; key: string }) {
  send({ idempotencyKey: rest.key });
}
retry(() => forward({ a: 1, key: crypto.randomUUID() }));
retry(() => forward({ a: 1, key: existing }));
