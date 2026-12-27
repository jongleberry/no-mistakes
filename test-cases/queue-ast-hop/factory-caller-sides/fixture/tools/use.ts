import { mixed } from "../src/factory";

export function produce(queue, job) {
  return mixed(queue, job);
}
