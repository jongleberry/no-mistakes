import { retry, nextId } from "./b";
declare function send(value: unknown): void;
retry(() => send({ idempotencyKey: nextId() }));
