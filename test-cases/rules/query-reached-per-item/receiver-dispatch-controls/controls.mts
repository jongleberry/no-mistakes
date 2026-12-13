declare function write(): number;
abstract class Local {
  read() { return write() }
  run(ids: number[]) {
    for (const id of ids) this.read()
  }
}
class Cached extends Local { read() { return 0 } }
new Cached().run([1, 2])

export abstract class PublicBase {
  read() { return write() }
  run(ids: number[]) {
    for (const id of ids) this.read()
  }
}
class LocalCache extends PublicBase { read() { return 0 } }
new LocalCache().run([1, 2])

abstract class Shared {
  read() { return write() }
  run(ids: number[]) {
    for (const id of ids) this.read()
  }
}
class First extends Shared { read() { return 0 } }
class Second extends Shared {}
new First().run([1, 2])
new Second().run([1, 2])

abstract class Ancestor {
  read() { return write() }
  run(ids: number[]) {
    for (const id of ids) this.read()
  }
}
export class PublicCache extends Ancestor { read() { return 0 } }
class Restored extends PublicCache { read() { return write() } }
new PublicCache().run([1, 2])
new Restored().run([1, 2])

abstract class Instance {
  read() { return write() }
  run(ids: number[]) {
    for (const id of ids) this.read()
  }
}
class StaticOnly extends Instance { static read() { return 0 } }
new StaticOnly().run([1, 2])

abstract class Runner {
  read() { return write() }
  run(ids: number[]) {
    for (const id of ids) this.read()
  }
}
class Forwarding extends Runner {
  read() { return 0 }
  run(ids: number[]) { super.run(ids) }
}
new Forwarding().run([1, 2])

abstract class GetterBase {
  read() { return write() }
  run(ids: number[]) {
    for (const id of ids) this.read()
  }
}
class GetterChild extends GetterBase {
  static get read() { return 0 }
  run(ids: number[]) { super.run(ids) }
}
new GetterChild().run([1, 2])

abstract class Quiet {
  read() { return 0 }
  run(ids: number[]) {
    for (const id of ids) this.read()
  }
}
export class Live extends Quiet { read() { return write() } }
new Live().run([1, 2])

abstract class Sibling {
  read() { return 0 }
  run(ids: number[]) {
    for (const id of ids) this.read()
  }
}
class Regular extends Sibling {}
class Once extends Sibling {
  read() { return write() }
  run(ids: number[]) { this.read() }
}
new Regular().run([1, 2])
new Once().run([1, 2])

abstract class Parent {
  read() { return 0 }
  run(ids: number[]) {
    for (const id of ids) this.read()
  }
}
class Other extends Parent {}
class Forward extends Parent {
  read() { return write() }
  run(ids: number[]) { super.run(ids) }
}
new Other().run([1, 2])
new Forward().run([1, 2])

abstract class RefreshBase {
  read() { return 0 }
  run(ids: number[]) {
    for (const id of ids) this.read()
  }
}
class Idle extends RefreshBase {}
class Refreshed extends RefreshBase {
  read() { return write() }
  run(ids: number[]) { this.read() }
  refresh(ids: number[]) { super.run(ids) }
}
new Idle().run([1, 2])
new Refreshed().refresh([1, 2])
