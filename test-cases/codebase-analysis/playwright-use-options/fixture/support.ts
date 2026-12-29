export const options = {}
options.baseURL = 'https://example.org/cart/'
export const getOptions = () => ({ baseURL: 'https://example.org/cart/' })
export async function asyncOptions() {
  return { baseURL: 'https://example.org/cart/' }
}
export const getConfig = () => ({ opts: getOptions() })
export const getLocale = async () => ({ locale: 'en' })
export const middleware = { use(options) {} }
export const dynamic = {}
dynamic.baseURL = process.env.BASE
export const harmless = {}
harmless.locale = 'en'
export const getCart = () => ({ baseURL: 'https://example.org/cart/' })
