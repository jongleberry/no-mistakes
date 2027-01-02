import { retry } from "@sample/retry";
declare function send(value: unknown): void;
declare const input: unknown;
import { simple, nested, headers, record } from "./helpers";
retry(() => simple());
retry(() => nested(undefined));
retry(() => headers());
retry(() => record({}));
retry(() => {
  const { opts = { idempotencyKey: crypto.randomUUID() } } = {};
  send(opts);
});
retry(() => {
  const [h = new Headers([["Idempotency-Key", crypto.randomUUID()]])] = [];
  send(h);
});
retry(() => {
  const { opts = { idempotencyKey: crypto.randomUUID() } } = input;
  send(opts);
});
retry(() => {
  const { opts = { idempotencyKey: crypto.randomUUID() } } = { opts: {} };
  const [h = new Headers([["Idempotency-Key", crypto.randomUUID()]])] = [{}];
  send({ opts, h });
});
retry(() => simple({ idempotencyKey: "fixed" }));
retry(() => nested({ opts: { idempotencyKey: "fixed" } }));
retry(() => headers({}));
retry(() => record({ h: {} }));
function unknown(opts = { idempotencyKey: crypto.randomUUID() }) { send(opts); }
retry(() => unknown(input));
function unknownHeaders(h = new Headers({ "Idempotency-Key": crypto.randomUUID() })) { send(h); }
retry(() => unknownHeaders(input));
retry(() => headers(new Headers()));
retry(() => simple(null));
retry(() => nested(void 0));
retry(() => record(input));
retry(() => {
  const [{ opts = { idempotencyKey: crypto.randomUUID() } } = {}] = [];
  send(opts);
});
retry(() => {
  const [{ opts = { idempotencyKey: crypto.randomUUID() } } = {}] = [{ opts: {} }];
  send(opts);
});
