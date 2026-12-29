import { mergeTests, test as base } from '@playwright/test'
import './write'
import { photo, account } from './options'

const home = base.extend({ baseURL: 'https://example.org/home/' })
const written = base.extend(photo)
const checkout = base.extend({ baseURL: 'https://example.org/checkout/' })

export const writtenLast = home.extend(photo)
export const literalLast = written.extend({ baseURL: 'https://example.org/checkout/' })
export const bothWritten = written.extend(account)
export const mergedWrittenLast = mergeTests(home, written)
export const mergedLiteralLast = mergeTests(written, checkout)
