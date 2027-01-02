const globalThis = { crypto: { randomUUID: () => "fixed" } };
export const fixed = globalThis.crypto.randomUUID;
