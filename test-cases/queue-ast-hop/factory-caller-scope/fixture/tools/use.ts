import { send } from "../src/factory";

export function produce(queue, job) {
  return send(queue, job);
}
