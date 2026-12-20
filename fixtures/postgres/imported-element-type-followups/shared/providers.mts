export const PROVIDERS = ['alpha', 'beta', 'gamma'] as const
export type Provider = (typeof PROVIDERS)[number]
