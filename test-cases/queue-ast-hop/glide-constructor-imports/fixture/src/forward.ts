import { BroadcastWorker as Subscriber } from "./barrel";
export function subscribe(name, processor, options = {}) {
  return new Subscriber(name, processor, options);
}
