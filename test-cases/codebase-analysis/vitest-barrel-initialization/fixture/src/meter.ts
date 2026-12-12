class Meter {
  accessor scale = import('./scale.json')
  range = import('./range.json')
}

export function makeMeter() {
  return new Meter()
}
