import { Batch, Single, Unlisted } from "./queues";
import { Many, One } from "./index";

export function publish(groups: string[][]) {
  for (const group of groups) {
    Single.send(group);
    Batch.send(group);
    One.send(group);
    Many.send(group);
    Unlisted.send(group);
  }
}
