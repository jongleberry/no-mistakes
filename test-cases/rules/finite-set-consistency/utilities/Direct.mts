const channels = ['api', 'web'] as const satisfies readonly string[]
export type Direct = Exclude<(typeof channels)[number], 'web'>
export default channels
