export function sendOne(item: string) {
  return item.length;
}

export function sendBatch(items: string[]) {
  return items.length;
}

export class Queue {
  static enqueue(item: string) { return item.length; }
  static sendBatch(items: string[]) { return items.length; }
}
