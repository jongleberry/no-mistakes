import { retry } from "./retry";
declare function send(value: unknown): void;
const existing = crypto.randomUUID();

function restCall(...values: string[]) {
  return values[0];
}
function restReduceCall(...values: string[]) {
  return values.reduce((acc, v) => acc + v, "");
}
function restDestructCall(...[first]: string[]) {
  return first;
}
function posRestCall(first: string, ...rest: string[]) {
  return `${first}-${rest[0]}`;
}
function mutatedRestCall(...values: string[]) {
  values.reverse();
  return values[0];
}
function argsCall() {
  return arguments[0];
}
function arrowMutatesArgs(_key: string) {
  const reset = () => {
    arguments[0] = "fixed";
  };
  reset();
  return arguments[0];
}
function immediateNonArrowArgs(_key: string) {
  [1].map(function () {
    send({ idempotencyKey: arguments[0] });
  });
}
function immediateArrowArgs(_key: string) {
  [1].map(() => {
    send({ idempotencyKey: arguments[0] });
  });
}
function arrowReadsArgs(_key: string) {
  const read = () => arguments[0];
  return read();
}

retry(() => {
  send({ idempotencyKey: restCall(crypto.randomUUID()) });
  send({ idempotencyKey: restCall(existing, crypto.randomUUID()) });
  send({ idempotencyKey: restCall(existing) });
  send({ idempotencyKey: restReduceCall(crypto.randomUUID()) });
  send({ idempotencyKey: restReduceCall(existing) });
  send({ idempotencyKey: restDestructCall(crypto.randomUUID()) });
  send({ idempotencyKey: restDestructCall(existing) });
  send({ idempotencyKey: posRestCall(crypto.randomUUID(), existing) });
  send({ idempotencyKey: posRestCall(existing, crypto.randomUUID()) });
  send({ idempotencyKey: posRestCall(existing, existing) });
  send({ idempotencyKey: mutatedRestCall(crypto.randomUUID()) });
  send({ idempotencyKey: mutatedRestCall(existing) });
  send({ idempotencyKey: argsCall(crypto.randomUUID()) });
  send({ idempotencyKey: argsCall(existing) });
  send({ idempotencyKey: arrowMutatesArgs(crypto.randomUUID()) });
  send({ idempotencyKey: arrowMutatesArgs(existing) });
  immediateNonArrowArgs(crypto.randomUUID());
  immediateArrowArgs(crypto.randomUUID());
  immediateArrowArgs(existing);
  send({ idempotencyKey: arrowReadsArgs(crypto.randomUUID()) });
  send({ idempotencyKey: arrowReadsArgs(existing) });
});
