export const names = ['a', 'b'] as const
export const mutatedNames = ['a', 'b'] as const
;(mutatedNames as unknown as string[]).push('c')
export let letNames = ['a', 'b'] as const
export const plainNames = ['a', 'b']
