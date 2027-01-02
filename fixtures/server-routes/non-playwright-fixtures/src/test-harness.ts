type Client = { fetch: (url: string) => Promise<unknown>; get: (url: string) => Promise<unknown>; delete: (url: string) => Promise<unknown> }
type Helper = { request: Client }
type Fixtures = { apiClient: Client; helper: Helper; db: Client }
type Callback = (fixtures: Fixtures, use?: (value: unknown) => Promise<void>) => Promise<void>

export function test(_name: string, _fn: Callback) {}
test.beforeEach = (_fn: Callback) => {}
test.extend = (_defs: Record<string, Callback>) => test
