export class Queue {
  #load(ready: boolean) { // no-mistakes-disable-line complexity: two states
    return ready ? 1 : 2;
  }

  run() {
    return this.#load(true);
  }
}

export const drain = (n: number) => { while (n-- > 0) step(n); }; // no-mistakes-disable-line complexity: one loop
function step(n: number) {
  return n;
}
