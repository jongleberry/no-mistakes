abstract class Base {
  constructor() {
    this.load();
  }

  abstract load(): void;
}

class Leaf extends Base {
  load(): void {
    require("./dep");
    void import("./dynamic-dep");
  }
}

new Leaf();
