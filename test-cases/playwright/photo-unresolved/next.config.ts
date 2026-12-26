export default {
  async rewrites() {
    return [{ source: '/feed', destination: '/elsewhere', has: [{ type: 'header', key: 'x-test' }] }]
  },
}
