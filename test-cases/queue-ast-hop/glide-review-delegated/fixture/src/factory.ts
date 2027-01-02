import { delegate } from "./helper";

export function createWorker(name, processor) {
  return delegate(name, processor);
}
