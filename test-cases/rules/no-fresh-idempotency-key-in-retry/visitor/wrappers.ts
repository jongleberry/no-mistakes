import { retry } from "@sample/retry";
import { nextId } from "@sample/ids";
declare function wrap<T>(fn: T): T;
export const wrappedRetry = wrap(retry);
export const stable = wrap(() => "fixed");
{
  const stable = wrap(nextId);
  void stable;
}
