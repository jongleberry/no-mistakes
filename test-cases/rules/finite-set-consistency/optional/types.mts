export type Parcel = { state?: 'new' | 'ready' }
export type Expected = 'new' | 'ready'
export interface Envelope { state?: 'new' | 'ready' | undefined }
export type Batch = { states?: ('new' | 'ready')[] }
export type Drift = { state?: 'new' | 'ready' | 'done' }
export type Missing = { label: string }
export type Broad = { state?: string }
export type Unknown = { state?: 'new' | Unresolved }
export type Empty = { state?: undefined }
export type Nullable = { state?: 'new' | 'ready' | null }
export type Combined = { id: number } & { state?: 'new' | 'ready' }
export type List = { states?: ('new' | 'ready')[] | undefined }
export type Ambiguous = { states?: ('new' | 'ready')[] | Unresolved | undefined }
export type Tagged = { kind?: 'box'; state?: 'new' | 'ready' } | { kind: 'bag' }
