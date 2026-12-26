export default {
  async redirects() {
    return [
      { source: '/redirect-has', destination: '/dashboard', permanent: false, has: [{ type: 'cookie', key: 'session' }] },
      { source: '/redirect-missing', destination: '/login', permanent: false, missing: [{ type: 'cookie', key: 'session' }] },
    ]
  },
  async rewrites() {
    return {
      beforeFiles: [
        { source: '/rewrite-has', destination: '/preview', has: [{ type: 'header', key: 'x-preview' }] },
        { source: '/rewrite-missing', destination: '/public', missing: [{ type: 'header', key: 'x-preview' }] },
      ],
      afterFiles: [
        { source: '/posts/7', destination: '/preview', has: [{ type: 'header', key: 'x-preview' }] },
      ],
    }
  },
}
