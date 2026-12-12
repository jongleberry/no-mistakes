class Queue {
  static enqueue(item: string) { return item.length; }
  static sendBatch(items: string[]) { return items.length; }
}

class BatchQueue {
  static enqueue(item: string) { return item.length; }
  static sendBatch(items: string[]) { return items.length; }
}

export { Queue as Other, BatchQueue as Queue };
