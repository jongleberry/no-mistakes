function audit() {
  return 1;
}

export class Store {
  private current = 0;

  get value(): number {
    audit();
    return this.current;
  }

  set value(next: number) {
    audit();
    this.current = next;
  }
}
