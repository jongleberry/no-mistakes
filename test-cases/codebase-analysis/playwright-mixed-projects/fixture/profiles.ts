export const profiles = {
  web: { projects: [{ testDir: 'stale' }] },
  ...overrides(),
}

export const restored = {
  ...overrides(),
  web: { testIgnore: '**/current/**', projects: [{ testDir: 'restored' }] },
}

export const web = { projects: [{ testDir: "namespace" }] }

export const unrelated = { other: {} }
