import { expect } from "vitest";
import * as errors from "./error-fixtures";
import { CrawlerTimeoutError, HttpError, User } from "./error-fixtures";

declare function parseFailure(): unknown;

class LocalCustomError extends CrawlerTimeoutError {}
class LocalMidError extends Error {}
class LocalLeafError extends LocalMidError {}
class LocalWrapper extends Error {}
class PlainError {}
class ChildPlainError extends PlainError {}
class ReplacementFactory {
  constructor() {
    return { ok: true };
  }
}
class SubReplacementFactory extends ReplacementFactory {}
function FnReplacementFactory() {
  return { ok: true };
}
class SubFnReplacementFactory extends (FnReplacementFactory as unknown as new () => object) {}
function LegacyError() {}
const Widget = class {};
const CustomInstanceWidget = class {
  static [Symbol.hasInstance]() {
    return false;
  }
};

// Positive cases (constructed-instanceof)
expect(new CrawlerTimeoutError("https://example.com")).toBeInstanceOf(Error);
expect(new Error("boom")).toBeInstanceOf(Error);
expect(new TypeError("bad")).toBeInstanceOf(Error);
expect(new CrawlerTimeoutError("https://example.com")).toBeInstanceOf(CrawlerTimeoutError);
expect(new LocalCustomError("https://example.com")).toBeInstanceOf(Error);
expect(new LocalLeafError("x")).toBeInstanceOf(Error);
expect(new LocalWrapper("x")).toBeInstanceOf(LocalWrapper);
expect(new Widget()).toBeInstanceOf(Widget);

const TimeoutCtor = CrawlerTimeoutError;
expect(new TimeoutCtor("https://example.com")).toBeInstanceOf(Error);

const err = new CrawlerTimeoutError("https://example.com");
expect(err).toBeInstanceOf(Error);

expect(new errors.CrawlerTimeoutError("https://example.com")).toBeInstanceOf(Error);

// no-mistakes-disable-next-line test-no-nullish-tolerant-assertion -- legacy constructor smoke check
expect(new CrawlerTimeoutError("https://example.com")).toBeInstanceOf(Error);

// Near-misses (allowed)
expect(parseFailure()).toBeInstanceOf(Error);
const parsed = parseFailure();
expect(parsed).toBeInstanceOf(Error);
expect(new PlainError()).toBeInstanceOf(Error);
expect(new ChildPlainError()).toBeInstanceOf(Error);
expect(new ReplacementFactory()).toBeInstanceOf(ReplacementFactory);
expect(new SubReplacementFactory()).toBeInstanceOf(SubReplacementFactory);
expect(new SubFnReplacementFactory()).toBeInstanceOf(SubFnReplacementFactory);
expect(new SubFnReplacementFactory()).toBeInstanceOf(FnReplacementFactory);
expect(new CustomInstanceWidget()).toBeInstanceOf(CustomInstanceWidget);
expect(new (LegacyError as unknown as new () => unknown)()).toBeInstanceOf(Error);
expect(new User("Ada")).toBeInstanceOf(Error);
expect(new CrawlerTimeoutError("https://example.com")).not.toBeInstanceOf(Error);
expect(new CrawlerTimeoutError("https://example.com")).toBeInstanceOf(HttpError);
declare function makeBase(): new () => object;
class DynamicBaseChild extends makeBase() {}
expect(new DynamicBaseChild()).toBeInstanceOf(DynamicBaseChild);
