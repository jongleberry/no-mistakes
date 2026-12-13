const configs = {}
configs.web = false
const stable = {
  web: {
    test: {
      projects: [{ test: { name: 'public-alias', include: ['public-alias/**/*.test.ts'] } }],
    },
  },
}
export { stable as configs }
