declare const customGlobal: typeof globalThis;
globalThis = customGlobal;

export const load = () => globalThis.fetch('https://example.test/users');
