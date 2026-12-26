export default {
  basePath: '/market',
  async redirects() {
    return [
      { source: '/old/:id', destination: '/fruit/:id', permanent: false },
      { source: '/lot/:id(\\d+)', destination: '/fruit/:id', permanent: false },
    ]
  },
  async rewrites() {
    return [{ source: '/stall', destination: '/fruit/42' }]
  },
}
