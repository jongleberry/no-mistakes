export default { test: { projects: [
  { test: { name: 'vitest', globals: true, runner: 'vitest', include: ['vitest.test.mts'] } },
  { test: { name: 'test', globals: true, runner: 'test', include: ['test.test.mts'] } },
  { test: { name: 'benchmark', globals: true, runner: 'benchmark', include: ['benchmark.test.mts'] } },
  { test: { name: 'default', globals: true, runner: 'default', include: ['default.test.mts'] } },
  { test: { name: 'plain', globals: true, include: ['plain.test.mts'] } },
] } }
