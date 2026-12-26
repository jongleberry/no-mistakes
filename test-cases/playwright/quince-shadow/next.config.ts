export default {
  basePath: '/market',
  async redirects() {
    return [
      { source: '/old/:id', destination: '/fruit/:id', permanent: false },
      { source: '/lot/:id(\\d+)', destination: '/fruit/:id', permanent: false },
    ]
  },
  async rewrites() {
    return {
      beforeFiles: [
        { source: '/gate', destination: '/fruit/43' },
        { source: '/gate', destination: '/old/43' },
        { source: '/entry', destination: '/old/42' },
        { source: '/old/42', destination: '/fruit/42' },
        { source: '/preview', destination: '/draft', has: [{ type: 'cookie', key: 'draft' }] },
        { source: '/remote', destination: 'https://example.org/remote', basePath: false },
      ],
      afterFiles: [{ source: '/stall', destination: '/fruit/42' }],
      fallback: [
        { source: '/lot/:number', destination: '/old/:number' },
        { source: '/bags/:path*', destination: '/old/bag' },
      ],
    }
  },
}
