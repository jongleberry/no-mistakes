import { retry, nextId } from "./a";
import * as other from "./b";
declare function send(value: unknown): void;

retry(() => send({ idempotencyKey: nextId() }));
other.retry(() => send({ idempotencyKey: other.nextId() }));
retry(() => send({ idempotencyKey: other.nextId() }));

import { retry as left } from "./left";
import { retry as right } from "./right";
left(() => send({ idempotencyKey: nextId() }));
right(() => send({ idempotencyKey: nextId() }));
