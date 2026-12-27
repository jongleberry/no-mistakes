import { start, mixed, exposed } from "./factory";
import { exposed as viaIndex } from "./index";

export function produce(queue, job, name, processor) {
  start(name, processor);
  mixed(queue, job);
  exposed(queue, job);
  viaIndex(queue, job);
}
