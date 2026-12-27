import { send } from "./factory";

export function run(queue, job) {
  send(queue, job);
}
