export const providers=['a','b','c'] as const
export type Provider=(typeof providers)[number]
export const loose=['a','b']
export type Loose=(typeof loose)[number]
export let moving=['a','b'] as const
export type Moving=(typeof moving)[number]
