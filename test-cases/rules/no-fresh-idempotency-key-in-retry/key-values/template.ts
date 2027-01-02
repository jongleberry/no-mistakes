import { retry } from "./retry";
declare function send(value: unknown): void;
declare const cond: boolean;
const existing = crypto.randomUUID();

retry(() => send({
  idempotencyKey: `${cond ? existing : crypto.randomUUID()}-${crypto.randomUUID()}`,
}));
retry(() => {
  const prefix = cond ? existing : crypto.randomUUID();
  const suffix = (crypto.randomUUID() as string);
  send({ idempotencyKey: `${prefix}-${suffix}` });
  send({ idempotencyKey: `${prefix}-${existing}` });
});
retry(() => send({ idempotencyKey: `${cond ? existing : "fixed"}-${existing}` }));
