import { retry } from "./retry";
import { map as repoMap } from "./mapper";
import * as mapper from "./mapper";

declare function send(value: unknown): void;
declare function load(): {
  then(onFulfilled?: unknown, onRejected?: unknown): string;
  catch(onRejected?: unknown): string;
};
declare function save(key: string): {
  finally(onFinally: () => unknown): string;
};
declare const items: { map(value: unknown): string };

const existing = crypto.randomUUID();

function forwardToMap(value: string) {
  send({ idempotencyKey: items.map(value) });
  send({ idempotencyKey: mapper.map(value) });
  send({ idempotencyKey: repoMap(value) });
}

function forwardStable(value: string) {
  send({ idempotencyKey: items.map(value) });
  send({ idempotencyKey: mapper.map(value) });
}

retry(() => {
  const tplKey = `order-${crypto.randomUUID()}`;
  const stableTpl = `order-${existing}`;
  send({ idempotencyKey: items.map(tplKey) });
  send({ idempotencyKey: mapper.map(tplKey) });
  send({ idempotencyKey: load().then(tplKey) });
  send({ idempotencyKey: load().catch(tplKey) });
  send({ idempotencyKey: items.map(stableTpl) });
  send({ idempotencyKey: mapper.map(stableTpl) });

  const concatKey = "order-" + crypto.randomUUID();
  const stableConcat = "order-" + existing;
  send({ idempotencyKey: items.map(concatKey) });
  send({ idempotencyKey: mapper.map(concatKey) });
  send({ idempotencyKey: items.map(stableConcat) });
  send({ idempotencyKey: mapper.map(stableConcat) });

  forwardToMap(crypto.randomUUID());
  forwardStable(existing);

  const make = () => crypto.randomUUID();
  const makeStable = () => existing;
  send({ idempotencyKey: load().then(() => crypto.randomUUID()) });
  send({ idempotencyKey: load().then(undefined, () => crypto.randomUUID()) });
  send({ idempotencyKey: load().catch(() => crypto.randomUUID()) });
  send({ idempotencyKey: items.map(make) });
  send({ idempotencyKey: items.map(crypto.randomUUID) });
  send({ idempotencyKey: load().then(() => existing) });
  send({ idempotencyKey: items.map(makeStable) });

  send({ idempotencyKey: save(existing).finally(() => crypto.randomUUID()) });
  send({ idempotencyKey: save(existing).finally(() => send({ idempotencyKey: crypto.randomUUID() })) });
  send({ idempotencyKey: save(existing).finally(() => existing) });
});
