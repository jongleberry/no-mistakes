import { retry } from "./retry";
declare function send(value: unknown): void;
declare const cond: boolean;
const existing = crypto.randomUUID();

retry(() => {
  let key = "";
  if (!key) key = crypto.randomUUID();
  send({ idempotencyKey: key });
});
retry(() => {
  let key: string | number = 0;
  key ||= crypto.randomUUID();
  send({ idempotencyKey: key });
});
retry(() => {
  const start = (false as const);
  let key: string | boolean = start;
  if (!(key as boolean)) key = crypto.randomUUID();
  send({ idempotencyKey: key });
});
retry(() => {
  let key = "";
  key ||= cond ? crypto.randomUUID() : existing;
  send({ idempotencyKey: key });
});
retry(() => {
  let key = "";
  key ??= crypto.randomUUID();
  if (key == null) key = crypto.randomUUID();
  send({ idempotencyKey: key });
});
retry(() => {
  let key = "fixed";
  if (!key) key = crypto.randomUUID();
  key ||= crypto.randomUUID();
  send({ idempotencyKey: key });
});
retry(() => {
  const { key = crypto.randomUUID() } = { key: "" };
  send({ idempotencyKey: key });
});
retry(() => {
  const [key = crypto.randomUUID()] = [false];
  send({ idempotencyKey: key });
});
retry(() => {
  let key = "";
  if (!key) key = existing;
  send({ idempotencyKey: key });
});
retry(() => {
  let key: number | string = 0;
  if (!key) key = crypto.randomUUID();
  send({ idempotencyKey: key });
});
retry(() => {
  let key: boolean | string = false;
  key ||= crypto.randomUUID();
  send({ idempotencyKey: key });
});
retry(() => {
  let key = "";
  key ||= crypto.randomUUID();
  send({ idempotencyKey: key });
});
retry(() => {
  let key = "";
  if (!key) key ??= crypto.randomUUID();
  send({ idempotencyKey: key });
});
retry(() => {
  let key = cond ? "" : "fixed";
  key ||= crypto.randomUUID();
  send({ idempotencyKey: key });
});
retry(() => {
  let key = ("" as string);
  (key as string) ||= crypto.randomUUID();
  send({ idempotencyKey: key });
});
retry(() => {
  let key: number | string = cond ? "" : 0;
  key ||= crypto.randomUUID();
  send({ idempotencyKey: key });
});
retry(() => {
  let key = cond ? "first" : "second";
  key ||= crypto.randomUUID();
  send({ idempotencyKey: key });
});
