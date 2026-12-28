type Options = { baseURL?: string, locale?: string, [key: string]: unknown }

const cart = 'https://example.org/cart/'
const key = process.env.KEY!

export const conditional: Options = {}
if (process.env.SITE) conditional.baseURL = process.env.SITE

export const attempt: Options = {}
try { attempt.baseURL = cart } catch {}

export const loop: Options = {}
for (const url of [cart]) loop.baseURL = url

export const nested: Options = {}
export function change() { nested.baseURL = cart }

export const alias: Options = { baseURL: 'https://example.org/photo/' }
const other = alias
other.baseURL = cart

export const assign: Options = {}
Object.assign(assign, { baseURL: cart })

export const removed: Options = { baseURL: 'https://example.org/cart/' }
delete removed.baseURL

export const computed: Options = {}
computed[key] = cart

export const chained: Options = {}
let value
value = chained.baseURL = cart

export const guard: Options = {}
process.env.SITE && (guard.baseURL = cart)

export const dynamic: Options = { baseURL: 'https://example.org/cart/' }
dynamic.baseURL = process.env.SITE

export const initial: Options = { baseURL: 'https://example.org/cart/' }

export const updated: Options = { baseURL: 'https://example.org/photo/' }
updated.baseURL = 'https://example.org/cart/'

export const locale: Options = {}
if (process.env.SITE) locale.locale = 'en'
try { locale.locale = 'en' } catch {}
for (const lang of ['en']) locale.locale = lang
export function translate() { locale.locale = 'en' }
const localized = locale
localized.locale = 'en'
Object.assign(locale, { locale: 'en' })
delete locale.locale
locale['locale'] = 'en'

export const clean: Options = {}

export const lookup: Record<string, Options> = { prod: { baseURL: cart } }

export const stale: Options = {}
stale.baseURL = 'https://example.org/cart/'
if (process.env.SITE) stale.baseURL = process.env.SITE

export const runtime: Options = { baseURL: process.env.SITE }
export const shadow: Options = {}
export function changeOther(shadow: Options) {
  shadow.baseURL = cart
}
export const assignedAlias: Options = {}
let target: Options
target = assignedAlias
target.baseURL = cart

export const selected: Options = { baseURL: 'https://example.org/photo/' }
const selectedAlias: Options = process.env.SITE ? selected : {}
selectedAlias.baseURL = cart

export const destination: Options = { baseURL: 'https://example.org/photo/' }
Object.assign(process.env.SITE ? destination : {}, { baseURL: cart })

export const argument: Options = { baseURL: 'https://example.org/photo/' }
changeOther(argument)

export const imported: Options = { baseURL: 'https://example.org/photo/' }
export function getOptions() { return { baseURL: 'https://example.org/cart/' } }

export const keyed: Options = {}
const harmless = 'locale'
keyed[harmless] = 'fr'
export function translateKey() {
  const key = harmless
  keyed[key] = 'en'
}

export const pageKey: Options = {}
const targetKey = 'baseURL'
pageKey[targetKey] = cart
