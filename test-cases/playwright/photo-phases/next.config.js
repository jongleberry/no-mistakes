const config = {
  output: 'standalone',
  async headers() { return [] },
  async redirects() {
    return [
      { source: '/old', destination: '/photo/42', permanent: false },
      { source: '/maybe', destination: '/photo/42', missing: [{ type: 'header', key: 'x-preview' }] },
    ]
  },
  rewrites: async () => ({
    fallback: [
      { source: '/photo/9', destination: '/other' },
      { source: '/last', destination: '/photo/42' },
    ],
    afterFiles: [{ source: '/photo/8', destination: '/photo/42' }],
    beforeFiles: [{ source: '/feed', destination: '/photo/42' }],
  }),
}
module.exports = config
