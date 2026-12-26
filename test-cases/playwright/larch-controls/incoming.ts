export default {
  async redirects() {
    return [
      { source: '/old/:id', destination: '/fruit/:id', permanent: false },
      { source: '/bridge/:id', destination: '/fruit/:id', permanent: false },
      { source: '/hidden/:id', destination: '/fruit/:id', permanent: false },
      { source: '/archive/:id', destination: '/fruit/:id', permanent: false },
      { source: '/legacy/:id', destination: '/fruit/:id', permanent: false },
    ]
  },
  async rewrites() {
    return {
      beforeFiles: [
        { source: '/alias/:id', destination: '/old/:id' },
        { source: '/entrance/:id', destination: '/bridge/:id' },
        { source: '/bridge/:id', destination: '/hidden/:id' },
      ],
      afterFiles: [{ source: '/legacy/:id', destination: '/archive/:id' }],
    }
  },
}
