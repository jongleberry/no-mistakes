import { retry } from "./retry";

export function submit(name: string, headers: Headers) {
  retry(() => {
    const map = new Map();
    map.set(name, crypto.randomUUID());
    map.set("Idempotency-Key", crypto.randomUUID());
    new URLSearchParams().append(name, crypto.randomUUID());
    headers.append(name, crypto.randomUUID());
    const h = new Headers();
    h.set(name, crypto.randomUUID());
    h.set("IDEMPOTENCY-KEY", crypto.randomUUID());
  });
}

export function shadow(Headers: typeof Map) {
  retry(() => {
    const map = new Headers();
    map.set("Idempotency-Key", crypto.randomUUID());
  });
}

import type { ClientRequest } from "node:http";
export function request(req: ClientRequest, name: string, web: Request) {
  retry(() => {
    req.setHeader(name, crypto.randomUUID());
    req.setHeader("Idempotency-Key", crypto.randomUUID());
    web.headers.set(name, crypto.randomUUID());
    const alias = web.headers;
    alias.append("Idempotency-Key", crypto.randomUUID());
  });
}
