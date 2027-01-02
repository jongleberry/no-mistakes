declare const customFetch: typeof fetch;
globalThis.fetch = customFetch;
globalThis['fetch'] = customFetch;

export const load = () => globalThis.fetch('https://example.test/users');
export const loadBare = () => fetch('https://example.test/users');
