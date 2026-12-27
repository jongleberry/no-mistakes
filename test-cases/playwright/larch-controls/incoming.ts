export default {
  async redirects() {
    return [
      { source: '/:locale(en|fr)/about', destination: '/help', permanent: false },
      { source: '/:lang/info', destination: '/guide/:lang', permanent: false },
      { source: '/choice', destination: '/fruit/45', permanent: false },
      { source: '/restored', destination: '/fruit/43', permanent: false },
      { source: '/blocked', destination: '/fruit/44', permanent: false },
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
        { source: '/gate/:id', destination: '/fruit/:id' },
        { source: '/gate/44', destination: '/blocked' },
        { source: '/side', destination: '/gate/43' },
        { source: '/gate/43', destination: '/restored' },
        { source: '/alias/:id', destination: '/old/:id' },
        { source: '/entrance/:id', destination: '/bridge/:id' },
        { source: '/bridge/:id', destination: '/hidden/:id' },
      ],
      afterFiles: [
        { source: '/legacy/:id', destination: '/archive/:id' },
        { source: '/offer', destination: '/fruit/45', has: [{ type: 'cookie', key: 'offer' }] },
        { source: '/offer', destination: '/choice' },
      ],
    }
  },
}
