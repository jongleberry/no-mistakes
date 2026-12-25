const config = { red: { enabled: false }, blue: { enabled: false } } as const
export const tables = Object.keys(config).map(key => ({ name: ['items', key].join('_'), enabled: config[key as keyof typeof config].enabled }))
