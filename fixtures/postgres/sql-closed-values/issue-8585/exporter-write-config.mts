const config = { red: { enabled: true }, blue: { enabled: false } } as const
export const tables = Object.keys(config).map(key => ({ name: ['items', key].join('_'), enabled: config[key as keyof typeof config].enabled }))
tables.push(more())
