import { retry } from "./retry";

declare function send(input: unknown): void;
retry(() => send({ idempotencyKey: crypto.randomUUID() }));
