const base = { "@/banner": "./mocks/banner-stub.tsx" };
Object.assign(base, { "@/card": "./mocks/card-stub.tsx" });
export const spread = { ...base };
export const entries = Object.entries(base).map(([find, replacement]) => ({ find, replacement }));
