import { randomUUID } from "node:crypto";
import { retry } from "./retry";
import {
  argsReduceTag,
  argsTag,
  destructTag,
  discardTag,
  posRestReduceTag,
  posRestTag,
  rawTag,
  reduceTag,
  restTag,
} from "./tag-helpers";
import { reexportedReduceTag, reexportedRestTag } from "./tag-barrel";
import * as tagNs from "./tag-helpers";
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
function localReduceTag(parts: TemplateStringsArray, ...values: string[]) {
  return parts.reduce((acc, p, i) => acc + p + (values[i] ?? ""), "");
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

retry(() => {
  send({ idempotencyKey: localReduceTag`order-${crypto.randomUUID()}` });
  send({ idempotencyKey: localReduceTag`order-${existing}` });
  send({ idempotencyKey: reduceTag`order-${crypto.randomUUID()}` });
  send({ idempotencyKey: reduceTag`order-${existing}` });
  send({ idempotencyKey: rawTag`order-${crypto.randomUUID()}` });
  send({ idempotencyKey: rawTag`order-${existing}` });
  send({ idempotencyKey: destructTag`order-${crypto.randomUUID()}` });
  send({ idempotencyKey: destructTag`order-${existing}` });
  send({ idempotencyKey: destructTag`order-${existing}-${crypto.randomUUID()}` });
  send({ idempotencyKey: ((parts: TemplateStringsArray, ...values: string[]) => `${parts[0]}${values[0]}`)`order-${crypto.randomUUID()}` });
  send({ idempotencyKey: ((parts: TemplateStringsArray, ...values: string[]) => parts.reduce((acc, p, i) => acc + p + (values[i] ?? ""), ""))`order-${crypto.randomUUID()}` });
  send({ idempotencyKey: ((parts: TemplateStringsArray, ...values: string[]) => `${parts[0]}${values[0]}`)`order-${existing}` });
  send({ idempotencyKey: restTag`order-${crypto.randomUUID()}` });
  send({ idempotencyKey: restTag`order-${existing}` });
  send({ idempotencyKey: reexportedRestTag`order-${crypto.randomUUID()}` });
  send({ idempotencyKey: reexportedReduceTag`order-${crypto.randomUUID()}` });
  send({ idempotencyKey: reexportedRestTag`order-${existing}` });
  send({ idempotencyKey: reexportedReduceTag`order-${existing}` });
  send({ idempotencyKey: tagNs.restTag`order-${crypto.randomUUID()}` });
  send({ idempotencyKey: tagNs.reduceTag`order-${crypto.randomUUID()}` });
  send({ idempotencyKey: tagNs.restTag`order-${existing}` });
  send({ idempotencyKey: tagNs.reduceTag`order-${existing}` });
  send({ idempotencyKey: posRestTag`a-${crypto.randomUUID()}-b-${existing}` });
  send({ idempotencyKey: posRestTag`a-${existing}-b-${crypto.randomUUID()}` });
  send({ idempotencyKey: posRestTag`a-${existing}-b-${existing}` });
  send({ idempotencyKey: posRestReduceTag`a-${existing}-b-${crypto.randomUUID()}` });
  send({ idempotencyKey: posRestReduceTag`a-${existing}-b-${existing}` });
  send({ idempotencyKey: argsTag`order-${crypto.randomUUID()}` });
  send({ idempotencyKey: argsTag`order-${existing}` });
  send({ idempotencyKey: argsTag`order-${existing}-${crypto.randomUUID()}` });
  send({ idempotencyKey: argsReduceTag`order-${crypto.randomUUID()}` });
  send({ idempotencyKey: argsReduceTag`order-${existing}` });
  send({ idempotencyKey: restTag`order-${crypto.randomUUID}` });
  send({ idempotencyKey: discardTag`order-${crypto.randomUUID}` });
  restTag`order-${crypto.randomUUID}`;
});
