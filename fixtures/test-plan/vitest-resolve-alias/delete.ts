const base = { "@/banner": "./mocks/banner-stub.tsx" };
delete base["@/banner"];
export const spread = { ...base };
export const entries = Object.entries(base).map(([find, replacement]) => ({ find, replacement }));
