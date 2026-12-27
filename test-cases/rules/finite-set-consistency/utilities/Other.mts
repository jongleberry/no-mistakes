export default interface Exclude<A, B> { value: B }
export type Other = Exclude<'api' | 'web', 'web'>
