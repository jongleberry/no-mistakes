import { withTx } from './tx'
import { enqueue } from '@sample/jobs'

export class Dispatcher {
  items: string[] = Object.assign([], { push: enqueue })

  run() {
    return withTx(async () => {
      this.items.push('ready')
    })
  }
}

const overridden: string[] = Object.assign([], { push: enqueue })

export class AliasedDispatcher {
  items: string[] = overridden

  run() {
    return withTx(async () => {
      this.items.push('aliased')
    })
  }
}

function makeItems(): string[] {
  return Object.assign([], { push: enqueue })
}

const makeArrowItems = (): string[] => Object.assign([], { push: enqueue })
const holder: { items: string[] } = { items: Object.assign([], { push: enqueue }) }

export class FactoryDispatcher {
  fromFunction: string[] = makeItems()
  fromArrow: string[] = makeArrowItems()
  fromMember: string[] = holder.items
  fromLiteral: string[] = ['built-in']
  fromGlobal: string[] = Array.from(['built-in'])

  run() {
    return withTx(async () => {
      this.fromFunction.push('factory')
      this.fromArrow.push('arrow')
      this.fromMember.push('member')
      this.fromLiteral.push('literal')
      this.fromGlobal.push('global')
    })
  }
}

declare function maybeNumber(): number
declare function maybeString(): string | undefined

export class OtherDispatcher {
  reused: Promise<void> = Promise.resolve(Object.assign(Promise.resolve(), { toString: enqueue }))
  fresh: Promise<string> = Promise.resolve('value')
  forged: Map<string, string> = Object.fromEntries([['set', enqueue]]) as unknown as Map<string, string>
  genuine: ((Map<string, string>)) = new Map()
  count: number = -1
  label: string = maybeString() + 'x'
  mode: string = 'left' || 'right'
  unknownUnary: number = -maybeNumber()
  unknownBinary: number = maybeNumber() - maybeNumber()
  unknownLogical: string = maybeString() ?? 'default'

  run() {
    return withTx(async () => {
      this.reused.toString()
      this.fresh.toString()
      this.forged.set('key', 'value')
      this.genuine.set('key', 'value')
      this.count.toFixed()
      this.label.toUpperCase()
      this.mode.toUpperCase()
      this.unknownUnary.toFixed()
      this.unknownBinary.toFixed()
      this.unknownLogical.toUpperCase()
    })
  }
}

declare const useEmpty: boolean

export class ConditionalDispatcher {
  items: string[] = useEmpty ? [] : ['ready']

  run() {
    return withTx(async () => {
      this.items.push('conditional')
    })
  }
}

const splitter = { [Symbol.split]: () => Object.assign([], { push: enqueue }) }
const replacer = {
  [Symbol.replace]: () => ({ toUpperCase: enqueue }),
}

export class PatternDispatcher {
  forgedParts: string[] = 'a,b'.split(splitter)
  forgedLabel: string = 'a'.replace(replacer as unknown as string, 'b')
  forgedLabels: string = 'a'.replaceAll(replacer as unknown as string, 'b')
  parts: string[] = 'a,b'.split(',')
  label: string = 'a'.replace(/a/, 'b')

  run() {
    return withTx(async () => {
      this.forgedParts.push('custom')
      this.forgedLabel.toUpperCase()
      this.forgedLabels.toUpperCase()
      this.parts.push('built-in')
      this.label.toUpperCase()
    })
  }
}

export class BuiltinDispatcher {
  map: ((ReadonlyMap<string, string>)) = new Map()
  set: ReadonlySet<string> = new Set()
  items: string[] = new Array()
  more: string[] = Array.of('value')
  blocked: Promise<string> = new Promise((resolve) => resolve('value'))
  finished: Promise<void> = Promise.resolve()
  pattern: RegExp = /yes/
  regex: RegExp = new RegExp('yes')
  label: string = `value`
  enabled: boolean = true
  count: bigint = 1n

  run() {
    return withTx(async () => {
      this.map.has('key')
      this.set.has('value')
      this.items.push('value')
      this.more.push('value')
      this.blocked.toString()
      this.finished.toString()
      this.pattern.test('yes')
      this.regex.test('yes')
      this.label.toUpperCase()
      this.enabled.valueOf()
      this.count.toString()
    })
  }
}

export class ReassignedDispatcher {
  replaced: string[] = []
  overridden: string[] = []
  control: string[] = []

  constructor() {
    this.replaced = Object.assign([], { push: enqueue })
  }

  replace() {
    this.overridden.push = enqueue
  }

  run() {
    return withTx(async () => {
      this.replaced.push('constructor')
      this.overridden.push('method')
      this.control.push('built-in')
    })
  }
}

export class EscapingDispatcher {
  items: string[] = []

  expose() {
    return this
  }

  run() {
    return withTx(async () => {
      this.items.push('escaped')
    })
  }
}

export class UninitializedDispatcher {
  items!: string[]

  run() {
    return withTx(async () => {
      this.items.push('no initializer')
    })
  }
}

export class ScalarDispatcher {
  label: string = 'plain'
  count: number = 2
  positive: number = +maybeNumber()
  negated: boolean = !maybeNumber()
  complement: bigint = ~1n
  typeName: string = typeof maybeNumber
  deleted: boolean = delete ({ enabled: true } as { enabled?: boolean }).enabled
  doubled: number = 2 * 2
  all: string = 'aa'.replaceAll('a', 'b')

  run() {
    return withTx(async () => {
      this.label.toUpperCase()
      this.count.toFixed()
      this.positive.toFixed()
      this.negated.valueOf()
      this.complement.toString()
      this.typeName.toUpperCase()
      this.deleted.valueOf()
      this.doubled.toFixed()
      this.all.toUpperCase()
    })
  }
}

export class UnionDispatcher {
  items: Map<string, string> | Set<string> = new Map()

  run() {
    return withTx(async () => {
      this.items.has('key')
    })
  }
}

export class ResultDispatcher {
  discarded: Map<string, string> = new Map()
  lookup: ReadonlyMap<string, string> = new Map()
  chained: Map<string, string> = new Map()
  passed: Map<string, string> = new Map()
  reversed: string[] = []
  callback: string[] = []

  prepare(consume: (map: Map<string, string>) => void) {
    this.discarded.set('key', 'value')
    const alias = this.chained.set('key', 'value')
    alias.has = () => { enqueue({ id: 'alias' }); return true }
    consume(this.passed.set('key', 'value'))
    return [this.reversed.reverse(), this.callback.map((...args) => args[2])]
  }

  run() {
    return withTx(async () => {
      const present = this.lookup.has('key')
      this.discarded.has('key')
      this.chained.has('key')
      this.passed.has('key')
      this.reversed.push('value')
      this.callback.push('value')
      return present
    })
  }
}

const computedKey = 'items' as 'computed'

export class ComputedFieldDispatcher {
  items: string[] = [];
  [computedKey] = Object.assign([], { push: enqueue })

  run() {
    return withTx(async () => {
      this.items.push('overwritten')
    })
  }
}

export class ComputedMethodDispatcher {
  items: string[] = []

  static [computedKey]() {}

  run() {
    return withTx(async () => {
      this.items.push('computed class member')
    })
  }
}
