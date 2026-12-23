const config = { a: { days: 30 }, d: {} } as const
export const tables = Object.keys(config).map(key => ({ name: key, days: config[key as keyof typeof config].days }))
