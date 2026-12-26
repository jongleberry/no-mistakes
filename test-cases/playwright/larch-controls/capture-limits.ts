export default {
  basePath: '/grove',
  async redirects() {
    return [
      { source: '/old/:id', destination: '/preview/:id', permanent: false, has: [{ type: 'cookie', key: 'preview' }] },
      { source: '/old/:id', destination: '/fruit/:id', permanent: false },
      { source: '/many/:path+', destination: '/orchard/pear', permanent: false },
      { source: '/any/:path*', destination: '/orchard/pear', permanent: false },
      { source: '/one/:path?', destination: '/orchard/pear', permanent: false },
      { source: '/welcome', destination: '/grove', permanent: false, basePath: false },
      { source: '/sprout/:seed', destination: '/', permanent: false },
    ]
  },
  async rewrites() {
    return [
      { source: '/pair/:id/:id', destination: '/fruit/:id' },
      { source: '/tree/:id*', destination: '/fruit/:id' },
      { source: '/berry/:id?', destination: '/fruit/:id' },
      { source: '/fruit/vendor', destination: '/vendor' },
      { source: '/orchard/:id', destination: '/fruit/:id' },
    ]
  },
}
