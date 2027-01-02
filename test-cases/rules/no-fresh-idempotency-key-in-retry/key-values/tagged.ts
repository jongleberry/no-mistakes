import { retry } from "./retry";
declare function send(value: unknown): void;
declare function tag(parts: TemplateStringsArray, ...args: string[]): string;
declare const cond: boolean;
const existing = crypto.randomUUID();

retry(() => send({ idempotencyKey: tag`${crypto.randomUUID()}` }));
retry(() => {
  const make = crypto.randomUUID;
  const key = (tag`${existing}:${cond ? existing : make()}` as string);
  send({ idempotencyKey: key });
});
retry(() => send({ idempotencyKey: tag`${existing}` }));
