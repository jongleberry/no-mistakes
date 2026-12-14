function deliver(items: string[]) {
  return items.length;
}

class Base {
  static send(group: string[]) {
    return deliver(this.pack(group));
  }

  static pack(group: string[]) {
    return group.slice(0, 1);
  }
}

export class Single extends Base {}

export class Batch extends Base {
  static override pack(group: string[]) {
    return group;
  }
}

export class Unlisted extends Base {}
