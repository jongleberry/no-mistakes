import { retry } from "@sample/retry";

declare function send(value: unknown): void;
declare function tag(strings: TemplateStringsArray, value: unknown): void;

export class Store {
  submit() {
    retry(() => send({ idempotencyKey: crypto.randomUUID() }));
  }
}
export const Service = class {
  submit() {
    retry(() => send({ idempotencyKey: crypto.randomUUID() }));
  }
};
export const api = {
  submit() {
    retry(() => send({ idempotencyKey: crypto.randomUUID() }));
  },
};
export const Button = () => (
  <button onClick={() => retry(() => send({ idempotencyKey: crypto.randomUUID() }))} />
);
void retry(() => send({ idempotencyKey: crypto.randomUUID() }));
retry(() => void send({ idempotencyKey: crypto.randomUUID() }));
export function* tasks() {
  yield retry(() => send({ idempotencyKey: crypto.randomUUID() }));
}
tag`${retry(() => send({ idempotencyKey: crypto.randomUUID() }))}`;
retry(() => ((key: string) => send({ idempotencyKey: key }))(crypto.randomUUID()));
retry(() => send(...[{ idempotencyKey: crypto.randomUUID() }]));
