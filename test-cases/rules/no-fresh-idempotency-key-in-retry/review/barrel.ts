export * as tasks from "./retry";
export const generate = crypto.randomUUID;
declare function send(input: unknown): void;
export const callback = () => send({ idempotencyKey: crypto.randomUUID() });
