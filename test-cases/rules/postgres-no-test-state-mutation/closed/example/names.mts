const names = Object.freeze({
  a: 'oak', b: 'ash', c: 'elm', d: 'fir', e: 'pine', f: 'cedar',
  g: 'birch', h: 'maple', i: 'beech', j: 'palm', k: 'lime', l: 'yew',
  m: 'apple', n: 'pear', o: 'plum', p: 'peach', q: 'cherry',
})

export function pick(key: string) {
  if (typeof key !== 'string') throw new TypeError()
  if (!Object.hasOwn(names, key)) throw new RangeError()
  return names[key as keyof typeof names]
}
