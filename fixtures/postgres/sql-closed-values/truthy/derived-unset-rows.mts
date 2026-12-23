const config = { a: { days: 30 }, b: { days: 0 }, c: { days: null }, e: { days: { n: 1 } } } as const
export const tables = Object.keys(config).map(key => ({ name: key, days: config[key as keyof typeof config].days }))
