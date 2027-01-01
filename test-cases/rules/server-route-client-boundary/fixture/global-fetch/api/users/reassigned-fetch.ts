declare const customFetch: typeof fetch;
fetch = customFetch;

export const load = () => fetch('https://example.test/users');
export const loadGlobal = () => globalThis.fetch('https://example.test/users');
