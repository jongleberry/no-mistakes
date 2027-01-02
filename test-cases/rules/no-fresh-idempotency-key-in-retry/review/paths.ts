import { client } from "./clients";
import { client as ids } from "./ids";

declare function send(input: unknown): void;
client.run(() => send({ idempotencyKey: ids.issue() }));
client.run(() => send({ idempotencyKey: window.crypto.randomUUID() }));
