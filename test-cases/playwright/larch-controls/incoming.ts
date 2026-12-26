export default {
  async redirects() {
    return [
      { source: '/:locale(en|fr)/about', destination: '/help', permanent: false },
      { source: '/:lang/info', destination: '/guide/:lang', permanent: false },
      { source: '/draft', destination: '/published', permanent: false },
      { source: '/open', destination: '/fruit/12', permanent: false },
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
        { source: '/preview', destination: '/draft', missing: [{ type: 'cookie', key: 'draft' }] },
        { source: '/remote', destination: 'https://example.org/remote', basePath: false },
        { source: '/alias/:id', destination: '/old/:id' },
        { source: '/entrance/:id', destination: '/bridge/:id' },
        { source: '/bridge/:id', destination: '/hidden/:id' },
      ],
      afterFiles: [{ source: '/legacy/:id', destination: '/archive/:id' }],
    }
  },
}
