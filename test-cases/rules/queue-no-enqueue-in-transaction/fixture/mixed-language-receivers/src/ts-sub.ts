import { MidBaseOutbox, ProtectedOutbox, TsOnlyOutbox } from './jobs'

export class TsChild extends TsOnlyOutbox {
  other() { return ['ts'] }
}

export class TsProtectedChild extends ProtectedOutbox {
  protected items() {
    setTimeout(() => {}, 1)
    return ['protected']
  }
}

export class TsMidOutbox extends MidBaseOutbox {}
