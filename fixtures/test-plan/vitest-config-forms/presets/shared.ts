export const setups = {
  test: { setupFiles: ['./vitest.setup.ts'] },
}

export const projects = [
  { extends: true, test: { name: 'unit', include: ['src/**/*.test.ts'] } },
  { extends: true, test: { name: 'checks', include: ['checks/**/*.check.ts'] } },
]
