import { retry as direct } from "./missing";
import { retry as forwarded, nextId } from "./explicit";
import { retry as ambiguous } from "./incomplete";
import { retry } from "@sample/retry";
declare function send(value: unknown): void;
direct(() => send({ idempotencyKey: crypto.randomUUID() }));
forwarded(() => send({ idempotencyKey: crypto.randomUUID() }));
ambiguous(() => send({ idempotencyKey: crypto.randomUUID() }));
retry(() => send({ idempotencyKey: nextId() }));
