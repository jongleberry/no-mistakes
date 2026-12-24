import { beforeAll, beforeEach, expect, it } from "vitest";
import { createClient, onReady, shouldReset, Store } from "./support";

let once: Store;
let lazy: Store | undefined;
let branch: Store;
let afterReturn: Store;
let caught: Store;
let looped: Store;
let later: Store;
let logical: Store | undefined;
let chained: Store | undefined;
let total = 0;
let history: string[] = [];
let client: { retries: number };
let tried: Store;

beforeAll(() => {
  once = new Store();
});

beforeEach(() => {
  if (!lazy) lazy = new Store();
  logical ??= new Store();
  chained ||= (branch = new Store());
  for (const name of shouldReset()) looped = new Store(name);
  onReady(() => {
    later = new Store();
  });
  total += 1;
  history = history.concat("started");
  try {
    tried = new Store();
    client = createClient();
  } catch {
    caught = new Store();
  }
});

beforeEach(() => {
  if (!shouldReset()) return;
  afterReturn = new Store();
});

it("changes values that an earlier test may have left", () => {
  once.set("a", 1); // report
  lazy.set("a", 1); // report
  branch.set("a", 1); // report
  afterReturn.set("a", 1); // report
  caught.set("a", 1); // report
  looped.set("a", 1); // report
  later.set("a", 1); // report
  logical.set("a", 1); // report
  chained.set("a", 1); // report
  tried.set("a", 1); // report
  client.retries = 1; // report
  total = 5; // report
  history = ["test"]; // report
  expect(total).toBe(5);
});
