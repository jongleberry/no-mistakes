class MockApi {
  use(_handler: unknown) {}
}
export const mockApi = new MockApi()
export const handlers = { users: () => ({}) }
export const importedCall = () => handlers.users()
export const locale = () => ({ locale: 'en' })
