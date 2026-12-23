export const mutated = ['a', 'b'] as const
;(mutated as unknown as string[]).push('z')
