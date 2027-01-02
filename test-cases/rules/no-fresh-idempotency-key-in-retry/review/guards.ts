import { retry } from "./retry";

declare function send(input: unknown): void;

export function submit(mode: string, draft: { idempotencyKey?: string }) {
  let key: string | undefined;
  retry(() => {
    if (mode === "x") key = crypto.randomUUID();
    send({ idempotencyKey: key });
  });
  retry(() => {
    let local: string | undefined;
    local ??= crypto.randomUUID();
    send({ idempotencyKey: local });
  });
  retry(() => {
    let local: string | undefined;
    if (!local) local = crypto.randomUUID();
    send({ idempotencyKey: local });
  });
  retry(() => {
    const item: typeof draft = {};
    item.idempotencyKey ??= crypto.randomUUID();
    send(item);
  });
  retry(() => {
    const item: typeof draft = {};
    if (!item.idempotencyKey) item.idempotencyKey = crypto.randomUUID();
    send(item);
  });
  retry(() => {
    const alias = draft;
    alias.idempotencyKey ??= crypto.randomUUID();
    if (key == null) key = crypto.randomUUID();
    if (!draft.idempotencyKey) draft.idempotencyKey = crypto.randomUUID();
    send({ idempotencyKey: key });
  });
  retry(() => {
    if (!mode) draft.idempotencyKey = crypto.randomUUID();
    send(draft);
  });
  retry(() => {
    send({ idempotencyKey: key });
    key = crypto.randomUUID();
  });
}

export function guarded(stable: string) {
  retry(() => {
    let key = stable;
    key ??= crypto.randomUUID();
    send({ idempotencyKey: key });
  });
  retry(() => {
    let key: string | undefined;
    if (!stable) key = crypto.randomUUID();
    send({ idempotencyKey: key });
  });
}
