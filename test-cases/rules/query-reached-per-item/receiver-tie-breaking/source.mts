declare function write(): number
declare function txQuery(): number

export class EqualHopBase {
  read() { return write() }
  run(ids: number[]) { for (const id of ids) this.read() }
}

export class LongerLocalBase {
  helper() { return write() }
  read() { return this.helper() }
  run(ids: number[]) { for (const id of ids) this.read() }
}

export class TxLocalBase {
  read() { return txQuery() }
  run(ids: number[]) { for (const id of ids) this.read() }
}

export class QuietBase {
  read() { return 0 }
  run(ids: number[]) { for (const id of ids) this.read() }
}
