import { randomUUID } from "node:crypto";
import { retry } from "./retry";
declare function send(value: unknown): void;
declare function tag(parts: TemplateStringsArray, ...args: string[]): string;
declare const cond: boolean;
type Tag = (parts: TemplateStringsArray, ...args: string[]) => string;
const existing = crypto.randomUUID();

function freshTag(parts: TemplateStringsArray) {
  return `${parts[0]}-${crypto.randomUUID()}`;
}
function stableTag(parts: TemplateStringsArray) {
  return `${parts[0]}-${existing}`;
}

retry(() => send({ idempotencyKey: tag`${crypto.randomUUID()}` }));
retry(() => {
  const make = crypto.randomUUID;
  const key = (tag`${existing}:${cond ? existing : make()}` as string);
  send({ idempotencyKey: key });
});
retry(() => send({ idempotencyKey: tag`${existing}` }));

retry(() => {
  send({ idempotencyKey: (crypto.randomUUID as unknown as Tag)`order` });
  const producerAlias = (randomUUID as unknown as Tag);
  send({ idempotencyKey: ((producerAlias satisfies Tag)`order` as string) satisfies string });
  send({ idempotencyKey: freshTag`order` });
  const helperAlias = (freshTag as Tag);
  send({ idempotencyKey: ((helperAlias)`order` satisfies string) });
  send({ idempotencyKey: (freshTag satisfies Tag)`order` });
  const key = ((freshTag as Tag)`order` as string);
  send({ idempotencyKey: key });
});

retry(() => {
  send({ idempotencyKey: stableTag`order` });
  const stableAlias = (stableTag as Tag);
  send({ idempotencyKey: ((stableAlias satisfies Tag)`order` as string) satisfies string });
  const crypto = { randomUUID: ((_parts: TemplateStringsArray) => existing) as Tag };
  send({ idempotencyKey: crypto.randomUUID`order` });
  const freshTag = ((_parts: TemplateStringsArray) => existing) as Tag;
  send({ idempotencyKey: freshTag`order` });
  const randomUUID = ((_parts: TemplateStringsArray) => existing) as Tag;
  send({ idempotencyKey: randomUUID`order` });
});
