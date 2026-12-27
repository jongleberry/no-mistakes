export default {
  async redirects() {
    return [
      { source: '/old/:id', destination: '/next/:id', permanent: false },
      { source: '/old/start/:id', destination: '/next/:id', permanent: false },
      { source: '/cycle/:id', destination: '/next/:id/details', permanent: false },
      { source: '/next/:id', destination: '/fruit/:id', permanent: false },
      { source: '/next/:id/details', destination: '/cycle/:id', permanent: false },
    ]
  },
}
