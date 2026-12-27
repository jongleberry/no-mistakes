export default {
  basePath: '/market',
  async redirects() {
    return [
      { source: '/outside/:id', destination: '/market/fruit/:id', basePath: false, permanent: false },
      { source: '/export', destination: 'https://example.org/fruit', basePath: false, permanent: false },
    ]
  },
  async rewrites() {
    return [
      { source: '/stall', destination: '/fruit/42' },
      { source: '/old/:id', destination: '/fruit/:id' },
      { source: '/trail/:slug*', destination: '/fruit/:slug*' },
      { source: '/crate/:id+', destination: '/fruit/:id+' },
      { source: '/lot/:id(\\d+)', destination: '/fruit/:id' },
      { source: '/basket/:id?', destination: '/fruit/12' },
      { source: '/seed/:id([a-z]+)', destination: '/fruit/:id' },
      { source: '/remote', destination: 'https://example.org/stall', basePath: false },
    ]
  },
}
