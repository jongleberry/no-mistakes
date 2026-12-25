const config = { red: { enabled: true }, blue: { enabled: false } }
config.red.enabled = more()
export const tables = Object.keys(config).map(key => ({ name: ['items', key].join('_'), enabled: config[key as keyof typeof config].enabled }))
