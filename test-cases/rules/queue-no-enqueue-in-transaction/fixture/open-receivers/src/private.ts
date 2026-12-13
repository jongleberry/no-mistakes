export abstract class Internal {
  private helper() { return 1 }
  run() { return this.helper() }
}

export abstract class Extensible {
  protected helper() { return 2 }
  private invoke() { return this.helper() }
  run() { return this.invoke() }
}
