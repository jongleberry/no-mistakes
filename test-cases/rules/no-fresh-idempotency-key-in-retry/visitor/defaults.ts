import { retry } from "@sample/retry";
declare function send(value: unknown): void;
declare const key: string;
declare const input: { opts?: { token: string } };

function object({ opts: { token } = { token: crypto.randomUUID() } }) {
  send({ idempotencyKey: token });
}
function array([[token] = [crypto.randomUUID()]]) {
  send({ idempotencyKey: token });
}
retry(() => object({}));
retry(() => array([]));
retry(() => object({ opts: { token: "fixed" } }));
retry(() => array([["fixed"]]));
retry(() => {
  const { opts: { token } = { token: crypto.randomUUID() } } = {};
  send({ idempotencyKey: token });
});
retry(() => {
  const [[token] = [crypto.randomUUID()]] = [];
  send({ idempotencyKey: token });
});
retry(() => {
  const { [key]: idempotencyKey = crypto.randomUUID() } = { idempotencyKey: "stable" };
  send({ idempotencyKey });
});
retry(() => {
  const { opts: { token } = { token: crypto.randomUUID() } } = input;
  send({ idempotencyKey: token });
});
function nested({ opts: { idempotencyKey } = { idempotencyKey: crypto.randomUUID() } }) {
  send({ idempotencyKey });
}
retry(() => nested({}));
function supplied({ opts: { idempotencyKey } = { idempotencyKey: crypto.randomUUID() } }) {
  send({ idempotencyKey });
}
retry(() => supplied({ opts: { idempotencyKey: "stable" } }));
function unknown({ opts: { token } = { token: crypto.randomUUID() } }) {
  send({ idempotencyKey: token });
}
retry(() => unknown(input));
retry(() => {
  const { opts: { idempotencyKey } = { idempotencyKey: crypto.randomUUID() } } = {};
  send({ idempotencyKey });
});
function read({ items: [{ token } = { token: crypto.randomUUID() }] = [] } = {}) {
  return token;
}
retry(() => send({ idempotencyKey: read() }));
