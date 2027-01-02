import { retry } from "./retry";

declare function send(input: unknown): void;
declare const cached: string | undefined;

function b() {
  send({ idempotencyKey: crypto.randomUUID() });
}
const a = () => b();
retry(() => a());

function maybe() {
  if (cached) return cached;
  return crypto.randomUUID();
}
retry(() => send({ idempotencyKey: maybe() }));

function partial() {
  if (!cached) return crypto.randomUUID();
}
retry(() => send({ idempotencyKey: partial() }));

const pass = (key: string) => key;
retry(() => send({ idempotencyKey: pass(crypto.randomUUID()) }));
retry(() => send({ idempotencyKey: String(String(String(String(String(String(String(crypto.randomUUID()))))))) }));
retry(() => send({ idempotencyKey: !cached && crypto.randomUUID() }));
retry(() => send({ idempotencyKey: "fixed".replace(crypto.randomUUID(), "") }));
retry(() => {
  const key = crypto.randomUUID();
  const local = () => send({ idempotencyKey: key });
  local();
});

const c = () => a();
const d = () => c();
const e = () => d();
retry(() => d());
retry(() => e());
function both(flag: boolean) {
  if (flag) return crypto.randomUUID();
  return crypto.randomUUID();
}
retry(() => send({ idempotencyKey: both(Boolean(cached)) }));

retry(() => {
  const key = crypto.randomUUID();
  const alias = key;
  send({ idempotencyKey: alias });
});
retry(() => send({ idempotencyKey: crypto.randomUUID(), ...overrides }));
declare const overrides: Record<string, unknown>;
declare const args: [string];
function pick(first: string, ..._rest: string[]) {
  return first;
}
retry(() => send({ idempotencyKey: pick(...args, crypto.randomUUID()) }));
