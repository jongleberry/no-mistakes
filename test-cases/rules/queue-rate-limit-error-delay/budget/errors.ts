export class RetryError extends Error {
  constructor(readonly context: number[], readonly delay: number) { super(); }
}
export class OptionsError extends Error {
  constructor(readonly options: { delay: number; other?: unknown }) { super(); }
}
