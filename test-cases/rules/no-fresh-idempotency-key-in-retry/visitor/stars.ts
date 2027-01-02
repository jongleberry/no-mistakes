import { retry } from "./barrel";
import { nextId } from "./ids";
import { retry as conflict } from "./conflict";
import { retry as unknown } from "./unresolved";

declare function send(value: unknown): void;
retry(() => send({ idempotencyKey: crypto.randomUUID() }));
retry(() => send({ idempotencyKey: nextId() }));
conflict(() => send({ idempotencyKey: crypto.randomUUID() }));
unknown(() => send({ idempotencyKey: crypto.randomUUID() }));

import { wrapped } from "./ids";
import { retry as again } from "./aliases";
again(() => send({ idempotencyKey: crypto.randomUUID() }));
retry(() => send({ idempotencyKey: wrapped() }));
