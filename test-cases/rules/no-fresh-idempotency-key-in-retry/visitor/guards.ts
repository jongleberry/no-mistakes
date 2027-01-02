import { retry } from "@sample/retry";
import type { ClientRequest } from "node:http";

type Draft = { idempotencyKey?: string };
declare const captured: Draft;
declare const skip: boolean;
declare const request: ClientRequest;
const headers = new Headers();

function ensure(draft: Draft) {
  if (draft.idempotencyKey) return;
  draft.idempotencyKey = crypto.randomUUID();
}
retry(() => ensure(captured));
retry(() => {
  const draft: Draft = {};
  if (draft["idempotencyKey"] != null) return;
  draft.idempotencyKey = crypto.randomUUID();
});
retry(() => {
  if (skip) { throw new Error(); }
  captured.idempotencyKey = crypto.randomUUID();
});
retry(() => {
  if (headers.has("Idempotency-Key")) return;
  headers.set("Idempotency-Key", crypto.randomUUID());
  headers.append("Idempotency-Key", crypto.randomUUID());
  request.setHeader("Idempotency-Key", crypto.randomUUID());
});
retry(() => {
  if (skip) return;
  const draft: Draft = {};
  draft.idempotencyKey ??= crypto.randomUUID();
});
retry(() => {
  if (skip) { if (captured.idempotencyKey) return; }
  captured.idempotencyKey = crypto.randomUUID();
});
retry(() => {
  const draft: Draft = {};
  if (!draft.idempotencyKey) {
    if (skip) draft.idempotencyKey = crypto.randomUUID();
  }
});
retry(() => {
  if (skip) return;
  ensure({});
});
retry(() => {
  if (captured.idempotencyKey !== undefined) throw new Error();
  captured.idempotencyKey = crypto.randomUUID();
});
retry(() => {
  if (skip) return;
  const h = new Headers([["Idempotency-Key", crypto.randomUUID()]]);
  return { idempotencyKey: crypto.randomUUID(), h };
});
retry(() => {
  const draft: Draft = {};
  if (draft.idempotencyKey !== null) return;
  draft.idempotencyKey = crypto.randomUUID();
});
retry(() => {
  const draft: Draft = {};
  if (draft.idempotencyKey) return;
  draft.idempotencyKey = crypto.randomUUID();
});
retry(() => {
  if (captured.idempotencyKey) return;
  captured.idempotencyKey = crypto.randomUUID();
});
