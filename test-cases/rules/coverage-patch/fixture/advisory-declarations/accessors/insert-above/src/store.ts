function audit() {
  return 1;
}

export class Store {
  private current = 0;

  get value(): number {
    const seen = this.current;
    audit();
    return seen;
  }

  set value(next: number) {
    audit();
    this.current = next;
  }
}
