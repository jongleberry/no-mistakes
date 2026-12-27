export default {
  basePath: '/market',
  async redirects() {
    return [{ source: '/:id', destination: '/fruit/:id', permanent: false }]
  },
}
