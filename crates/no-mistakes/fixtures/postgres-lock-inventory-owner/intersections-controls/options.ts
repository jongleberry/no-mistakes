import { write, type QueryOptions } from '@db/psql'

export function wrapped(options: Readonly<({ signedAt?: Date } & QueryOptions)>) {
  const run = options.query ?? write
  return run('SELECT id FROM wrapped FOR UPDATE')
}

export function generic(options: QueryOptions<string> & { readonly extra: number }) {
  const run = options.query ?? write
  return run('SELECT id FROM generic_options FOR UPDATE')
}

export function unknownFallback(options: QueryOptions & {}, other: Function) {
  const run = options.query ?? other
  return run('SELECT id FROM uncertain FOR UPDATE')
}

export function unreadable(options: QueryOptions & {}, text: string) {
  const run = options.query ?? write
  return run(text)
}

export function replaced(options: QueryOptions & {}, other: Function) {
  options.query = other
  const run = options.query ?? write
  return run('SELECT id FROM replaced FOR UPDATE')
}

export function unrelated(options: Other & { signedAt?: Date }, other: Function) {
  const run = options.query ?? other
  return run('SELECT id FROM unrelated FOR UPDATE')
}

export function mixed(options: (QueryOptions | Other) & { signedAt?: Date }) {
  const run = options.query ?? write
  return run('SELECT id FROM mixed FOR UPDATE')
}

export function shadowed(options: QueryOptions, write: Function) {
  const run = options.query ?? write
  return run('SELECT id FROM shadowed FOR UPDATE')
}

export function opaque(options: QueryOptions & Box<string>) {
  const run = options.query ?? write
  return run('SELECT id FROM opaque FOR UPDATE')
}
