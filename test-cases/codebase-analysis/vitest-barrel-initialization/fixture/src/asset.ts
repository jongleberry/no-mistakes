import config from './config.json'
Reflect.set(globalThis, 'lampConfig', config.status)
export const status = config.status
