export default {
  basePath: '/shop',
  async rewrites() {
    return [{ source: '/old/:id', destination: '/fruit/:id' }]
  },
}
