export const KINDS = ['alpha', 'beta', 'gamma'] as const
export type Kind = (typeof KINDS)[number]
