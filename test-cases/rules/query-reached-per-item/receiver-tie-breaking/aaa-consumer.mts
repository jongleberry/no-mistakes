import { EqualHopBase, LongerLocalBase, QuietBase, TxLocalBase } from './source.mjs'
declare function write(): number

class AaaEqualSub extends EqualHopBase {
  read() { return write() }
}

class AaaShorterSub extends LongerLocalBase {
  read() { return write() }
}

class AaaNonTxSub extends TxLocalBase {
  read() { return write() }
}

class AaaOnlySinkSub extends QuietBase {
  read() { return write() }
}

new AaaEqualSub().run([1, 2])
new AaaShorterSub().run([1, 2])
new AaaNonTxSub().run([1, 2])
new AaaOnlySinkSub().run([1, 2])
