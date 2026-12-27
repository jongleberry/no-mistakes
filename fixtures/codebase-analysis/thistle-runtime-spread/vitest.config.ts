export default { ...(flag ? { resolve: { alias: mappings } } : {}), test: { include: ["meadow.test.ts"] } };
