export default {
  async redirects() {
    return [
      { source: '/old/:id', destination: '/next/:id', permanent: false },
      { source: '/next/:id', destination: '/fruit/:id', permanent: false },
    ]
  },
}
