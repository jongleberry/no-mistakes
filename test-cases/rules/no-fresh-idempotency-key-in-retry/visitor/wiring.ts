import { retry } from "@sample/retry";
import { nextId } from "@sample/ids";
import { stable, wrappedRetry } from "./wrappers";
declare function send(value: unknown): void;
declare const pair: [string, string];
declare const rest: [string];
const headers = new Headers();

wrappedRetry(() => send({ idempotencyKey: nextId() }));
retry(() => send({ idempotencyKey: stable() }));
function getProducer() { return nextId; }
retry(() => {
  const id = getProducer();
  send({ idempotencyKey: id() });
});
retry(() => {
  headers.set(...pair);
  headers.append("Idempotency-Key", ...rest);
});
