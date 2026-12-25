module.exports = {
  test: { include: ['src/**/*.test.ts'], setupFiles: ['./vitest.setup.ts'] },
}

if (process.env.ALL) {
  module.exports.test.include.push('checks/**/*.check.ts')
}
