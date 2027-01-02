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

retry(() => {
  const draft: Draft = {};
  const init = () => { draft.idempotencyKey ??= crypto.randomUUID(); };
  init();
  send(draft);
});
retry(() => {
  const draft: Draft = {};
  return Promise.resolve().then(() => {
    draft.idempotencyKey ||= crypto.randomUUID();
    send(draft);
  });
});
retry(() => {
  let key: string | undefined;
  const init = () => { key ??= crypto.randomUUID(); };
  init();
  send({ idempotencyKey: key });
});
retry(() => {
  let key: string;
  function init() { key = crypto.randomUUID(); }
  init();
  send({ idempotencyKey: key });
});
retry(() => {
  let key: string | undefined;
  const init = () => { key = crypto.randomUUID(); };
  send({ idempotencyKey: key });
  if (existing) init();
  send({ idempotencyKey: key });
});
retry(() => {
  let key: string | undefined;
  (() => { key ||= crypto.randomUUID(); })();
  const copy = key;
  send({ idempotencyKey: copy });
});
retry(() => {
  const init = () => { captured.idempotencyKey ??= crypto.randomUUID(); };
  init();
});
retry(() => {
  let key: string | undefined;
  return Promise.resolve().then(() => {
    key ??= crypto.randomUUID();
    send({ idempotencyKey: key });
  });
});
function fromClosure() {
  let key: string | undefined;
  const init = () => { key ??= crypto.randomUUID(); };
  init();
  return key;
}
retry(() => send({ idempotencyKey: fromClosure() }));
retry(() => {
  let key: string | undefined;
  function init() {
    if (key) return;
    key = crypto.randomUUID();
  }
  init();
  send({ idempotencyKey: key });
});
retry(() => {
  let draft = captured;
  draft.idempotencyKey ??= crypto.randomUUID();
  draft = {};
  draft.idempotencyKey ??= crypto.randomUUID();
});
retry(() => {
  const draft: Draft = {};
  draft.idempotencyKey = "fixed";
  draft.idempotencyKey ??= crypto.randomUUID();
});
retry(() => {
  const draft: Draft = {};
  const init = () => { draft.idempotencyKey ??= crypto.randomUUID(); };
  return Promise.resolve().then(init);
});
