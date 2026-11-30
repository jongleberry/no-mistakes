import { withTx } from './tx'

const Map = customConstructor

class Matching {
  [key: string]: unknown
  #privateItems: string[] = []
  static hidden: string[] = []
  accessor marker = 0
  static accessor staticMarker = 0
  static { this.hidden.push('static') }

  repeated: string = ''
  repeated: string = 'updated'
  conflicting: string = ''
  conflicting: number = 1
  stringResult: string = 'text'
  badCallback: string = 'text'
  builtinCallback: RegExp = /text/
  arrayWithoutResultProof: string[] = []
  unsupportedDefault: Promise<string> = Promise.resolve()
  ignoredMap: Map<string, number> = new Map()
  qualified: number = new custom.Constructor()
  grouped: number = +(+ (+ (+ (+ (+ (+ (+ (+ value))))))))
  unknownConditional: string = condition ? opaque : 'text'
  unknownLogical: string = opaque || 'text'
  called: string = unknown()
  noPattern: string[] = 'text'.split()
  invalidPattern: string[] = 'a,b'.split(...args)
  nullary: Promise<string> = Promise.resolve()
  shadowed: string = Map.from([])
  negatedUnknown: number = -opaque
  incompatible: number = 'text'

  run() {
    tag`template`
    withTx(() => {
      this.repeated.trim()
      this.conflicting.trim()
      this.stringResult.replace('a', () => 'b')
    })
    this.badCallback.map(value => value)
    this.builtinCallback.replace('a', () => 'b')
    this.arrayWithoutResultProof.some(value => value)
    this.unsupportedDefault.then(value => value)
    this.ignoredMap.get('a')
    this.qualified.toFixed()
    this.grouped.toFixed()
    this.unknownConditional.trim()
    this.unknownLogical.trim()
    this.called.trim()
    this.noPattern.join(',')
    this.invalidPattern.join(',')
    this.nullary.then(value => value)
    this.shadowed.trim()
    this.negatedUnknown.toFixed()
    this.incompatible.toFixed()
  }
}

class Escaped {
  items: string[] = []
  run() {
    observe(this)
    this.items.push('ready')
  }
}

class StaticDecorators {
  items: string[] = []
  run() {
    class Keys {
      @mutateInstance(this.items) static method() {}
      @mutateInstance(this.items) static property = 0
      @mutateInstance(this.items) static accessor marker = 0
    }
    withTx(() => {
      this.items.push('decorated')
    })
  }
}

class StaticComputedKeys {
  items: string[] = []
  run() {
    class Keys {
      static [(mutateInstance(this.items), 'method')]() {}
      static [(mutateInstance(this.items), 'property')] = 0
      static accessor [(mutateInstance(this.items), 'marker')] = 0
    }
    withTx(() => {
      this.items.push('computed')
    })
  }
}

class StaticBodies {
  items: string[] = []
  run() {
    class Keys {
      static {
        mutateInstance(this)
      }
      static accessor marker = mutateInstance(this)
    }
    withTx(() => {
      this.items.push('proven')
    })
  }
}
