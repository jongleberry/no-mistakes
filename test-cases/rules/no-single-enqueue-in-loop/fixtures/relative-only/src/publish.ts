import { enqueueItem } from "./widgets";
import { enqueueItem as enqueueOrder } from "./orders";

export function publish(items: string[]): void {
  for (const item of items) {
    enqueueItem(item);
    enqueueOrder(item);
  }
}
