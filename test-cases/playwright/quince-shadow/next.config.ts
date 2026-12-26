export default {
  basePath: '/market',
  async redirects() {
    return [
      { source: '/closed', destination: '/fruit/44', permanent: false },
      { source: '/middle', destination: '/fruit/44', permanent: false },
      { source: '/last', destination: '/fruit/44', permanent: false },
      { source: '/old/:id', destination: '/fruit/:id', permanent: false },
      { source: '/lot/:id(\\d+)', destination: '/fruit/:id', permanent: false },
    ]
  },
  async rewrites() {
    return {
      beforeFiles: [
        { source: '/gate', destination: '/fruit/43' },
        { source: '/gate', destination: '/old/43' },
        { source: '/closed', destination: '/middle' },
        { source: '/middle', destination: '/last' },
        { source: '/last', destination: '/old/44' },
        { source: '/entry', destination: '/old/42' },
        { source: '/old/42', destination: '/fruit/42' },
        { source: '/preview', destination: '/draft', has: [{ type: 'cookie', key: 'draft' }] },
        { source: '/remote', destination: 'https://example.org/remote', basePath: false },
      ],
      afterFiles: [
        { source: '/stall', destination: '/fruit/42' },
        { source: '/stall', destination: '/old/45' },
        { source: '/stand/:id', destination: '/fruit/:id' },
        { source: '/stand/:id', destination: '/old/:id' },
        { source: '/away', destination: 'https://example.org/away' },
        { source: '/away', destination: '/old/46' },
      ],
      fallback: [
        { source: '/basket', destination: '/fruit/47' },
        { source: '/basket', destination: '/old/47' },
        { source: '/lot/:number', destination: '/old/:number' },
        { source: '/bags/:path*', destination: '/old/bag' },
      ],
    }
  },
}
