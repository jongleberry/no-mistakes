export default {
  basePath: '/market',
  async redirects() {
    return [
      { source: '/gate', destination: '/', permanent: false },
      { source: '/aisle/:id', destination: '/', permanent: false },
      { source: '/', destination: '/fruit/42', permanent: false },
    ]
  },
}
