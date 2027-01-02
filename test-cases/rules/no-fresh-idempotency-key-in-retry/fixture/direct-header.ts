import { randomUUID } from "node:crypto";
import { retry } from "./retry";

declare function sendRequest(headers: HeadersInit | Headers): Promise<void>;

export async function directHeaderObject() {
  await retry(() => sendRequest({ headers: { "idempotency-key": crypto.randomUUID() } }));
}

export async function directHeaderMethod() {
  await retry(() => {
    const headers = new Headers();
    headers.set("Idempotency-Key", randomUUID());
    return sendRequest(headers);
  });
}

export async function directNewHeaders() {
  await retry(() => sendRequest(new Headers({ "Idempotency-Key": randomUUID() })));
}
