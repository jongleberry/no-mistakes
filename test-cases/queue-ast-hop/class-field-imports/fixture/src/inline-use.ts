import inline from "./inline";

export class Inline {
  private queue = inline;

  send() {
    this.queue.add("field-inline", {});
  }
}
