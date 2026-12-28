class MockApi {
  use(_handler: unknown) {}
}
export const mockApi = new MockApi()
export const handlers = { users: () => ({}) }
export const importedCall = () => handlers.users()
export const importedOptions = importedCall()
export const makeOptions = () => ({ baseURL: 'https://example.org/cart/' })
export const locale = () => ({ locale: 'en' })
export const pageFactory = () => ({ page: async () => {} })
const localeKey = 'locale'
export const computedLocale = () => ({ [localeKey]: 'en' })
