declare function send(value: unknown): void;
export function simple(opts = { idempotencyKey: crypto.randomUUID() }) { send(opts); }
export function nested({ opts } = { opts: { idempotencyKey: crypto.randomUUID() } }) { send(opts); }
export function headers(h = new Headers([["Idempotency-Key", crypto.randomUUID()]])) { send(h); }
export function record({ h = new Headers({ "Idempotency-Key": crypto.randomUUID() }) }) { send(h); }
