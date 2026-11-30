class Initializers {
  pattern: RegExp = /ready/
  constructedPattern: RegExp = new RegExp('ready')
  set: ReadonlySet<string> = new Set()
  map: ReadonlyMap<string, number> = new Map()
  mapWrites: Map<string, number> = new Map()
  setWrites: Set<string> = new Set()
  signed: (number) = -1 + ~2
  big: bigint = -1n * 2n
  flag: boolean = !unknown
  typeName: string = typeof unknown
  combined: string = 'prefix' + unknown
  labeled: string = condition ? 'yes' : 'no'
  logical: string = '' || 'fallback'
  replaced: string = 'abc'.replaceAll(/a/g, 'z')
  split: string[] = 'a,b'.split(/,/)
  array: string[] = new Array<string>()
  counted: number = +unknown
  empty: string = void unknown
  mixed: number = 1 + 2n
  wrongCollection: Set<string> = new Map()
  badFactory: string = 'x'.unknownMethod(1)
  unknownConstructor: number = new Unknown()

  run() {
    this.pattern.test('ready')
    this.constructedPattern.exec('ready')
    this.set.has('ready')
    this.map.get('ready')
    this.mapWrites.set('ready', 1)
    this.setWrites.add('ready')
    this.signed.toFixed()
    this.big.valueOf()
    this.flag.valueOf()
    this.typeName.trim()
    this.combined.toUpperCase()
    this.labeled.toLowerCase()
    this.logical.trim()
    this.replaced.trim()
    this.split.join(',')
    this.array.push('ready')
    this.counted.toExponential()
    this.empty.trim()
    this.mixed.toFixed()
    this.wrongCollection.has('ready')
    this.badFactory.trim()
    this.unknownConstructor.toFixed()
  }
}
