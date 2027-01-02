import { retry } from "@sample/retry";

type Draft = { idempotencyKey?: string };
declare function send(value: Draft): void;
declare function makeDraft(): { draft: Draft };
declare const captured: Draft;
declare const existing: string | undefined;

function lazy(key?: string) {
  key ??= crypto.randomUUID();
  send({ idempotencyKey: key });
}
retry(() => lazy());
function defaulted(idempotencyKey = crypto.randomUUID()) {
  send({ idempotencyKey });
}
retry(() => defaulted());
function key(value = crypto.randomUUID()) {
  return value;
}
retry(() => send({ idempotencyKey: key(undefined) }));
retry(() => send({ idempotencyKey: key("stable") }));
retry(() => send({ idempotencyKey: key(existing) }));
function unpack({ token = crypto.randomUUID() }: { token?: string } = {}) {
  send({ idempotencyKey: token });
}
retry(() => unpack({}));
retry(() => unpack({ token: "fixed" }));
retry(() => {
  const { draft } = makeDraft();
  draft.idempotencyKey ??= crypto.randomUUID();
});
retry(() => {
  const { draft } = { draft: {} as Draft };
  draft.idempotencyKey ??= crypto.randomUUID();
});
function initialize(draft: Draft) {
  const alias = draft;
  alias.idempotencyKey ??= crypto.randomUUID();
}
retry(() => initialize(captured));
function initializeNew(draft: Draft) {
  draft.idempotencyKey ??= crypto.randomUUID();
}
retry(() => initializeNew({}));
retry(() => {
  const [draft] = [captured];
  draft.idempotencyKey ??= crypto.randomUUID();
});
retry((key = crypto.randomUUID()) => send({ idempotencyKey: key }));
retry(() => {
  const { draft } = makeDraft();
  const alias = draft;
  alias.idempotencyKey ??= crypto.randomUUID();
});
retry(() => send({ idempotencyKey: key(null) }));
