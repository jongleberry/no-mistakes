export default function config({ mode }: { mode: string }) {
  return {
    define: { __MODE__: mode },
    test: {
      include: ['src/**/*.test.ts', 'checks/**/*.check.ts'],
      setupFiles: ['./vitest.setup.ts'],
    },
  }
}
