import { paginateItems as pages, fetchItem } from "@example/sdk";
import * as sdk from "@example/sdk";

declare const tick: () => void;
declare const timerId: number;
declare const timers: {
  setInterval(fn: () => void, ms: number): number;
  clearInterval(id: number): void;
};
declare const page: { goto(url: string): Promise<string> };
declare class RateLimitedWorker {}
declare class StandardWorker {}
declare function blockingWait(): void;
declare function noop(): void;

(0, setInterval)(tick, 1000);
(1, 2, timers.setInterval)(tick, 1000);
((0, setInterval) as typeof setInterval)(tick, 1000);
(0, clearInterval)(timerId);
(0, timers.clearInterval)(timerId);

(0, pages)();
(0, fetchItem)();
const { paginateItems: loadPages, fetchItem: loadOne } = sdk;
(0, loadPages)();
(0, loadOne)();

(0, require)("@example/sdk");
(0, require)("@example/sdk").paginateItems();
(0, require)("@example/other");

new (0, RateLimitedWorker)();
new (0, StandardWorker)();

export async function navigationDiscard() {
  await (0, page.goto)("/discarded");
  const response = await (0, page.goto)("/captured");
  return response;
}

(0, blockingWait)();
(blockingWait, noop)();
