export default {
  async redirects() {
    return [{ source: '/away', destination: 'https://example.org/away', permanent: false }]
  },
  async rewrites() {
    return {
      beforeFiles: [{ source: '/proxy', destination: 'https://example.org/proxy' }],
      afterFiles: [{ source: '/local', destination: 'https://example.org/local' }],
    }
  },
}
