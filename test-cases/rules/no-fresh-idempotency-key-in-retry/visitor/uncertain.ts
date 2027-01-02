import { retry } from "@sample/retry";

declare function send(value: unknown): void;
declare function wrap(value: string): string;
declare function payload(value: string): object;
declare const existing: string | undefined;
declare const rest: string[];
declare const tuple: [string, string];
const headers = new Headers();
retry(() => {
  if (!headers.has("Idempotency-Key")) headers.set("Idempotency-Key", crypto.randomUUID());
  existing || headers.append("Idempotency-Key", crypto.randomUUID());
  headers.set("Idempotency-Key", crypto.randomUUID());
});
retry(() => send({ ...payload(existing ?? crypto.randomUUID()) }));
function forward(key: string, ..._rest: string[]) {
  send({ idempotencyKey: key });
}
retry(() => forward(...rest, crypto.randomUUID()));
retry(() => send({ idempotencyKey: wrap(crypto.randomUUID()) }));
retry(() => {
  const pair = { key: crypto.randomUUID() };
  send({ idempotencyKey: pair.key });
});
function buildHeaders() {
  const h = new Headers();
  h.set("Idempotency-Key", crypto.randomUUID());
  return h;
}
retry(() => new Headers(buildHeaders()));
retry(() => new Headers([tuple]));
