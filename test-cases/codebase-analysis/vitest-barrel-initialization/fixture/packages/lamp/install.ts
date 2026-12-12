import { setting } from './setting'

Reflect.set(globalThis, 'fixtureLamp', setting)

export const lamp = setting
