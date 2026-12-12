function register() {
  Reflect.set(globalThis, 'fixtureSwatch', 'amber')
  return 'warm'
}

export const computed = { [register()]: 'amber' }
