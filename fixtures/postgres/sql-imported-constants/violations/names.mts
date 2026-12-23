export const names = ['a', 'b'] as const
export type Name = (typeof names)[number]
