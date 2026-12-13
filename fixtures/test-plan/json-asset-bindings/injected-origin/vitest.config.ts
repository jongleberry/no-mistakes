// Let Node evaluate CommonJS assignments and default imports.
export default {
  test: {
    include: ['*.test.ts'],
    server: { deps: { external: [/\.cjs$/] } },
  },
};
