export const names = ['a', 'b'] as const
export const aliased = ['c', 'd'] as const
export const forwarded = ['e', 'f'] as const
export let reassigned = ['a', 'b'] as const
export const widened = ['a', 'b']
declare const more: string[]
export const spread = ['a', ...more] as const
declare function load(): readonly string[]
export const loaded = load()
