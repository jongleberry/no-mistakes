export default {
  basePath: '/market',
  async redirects() {
    return [
      { source: '/:locale(en|fr)/about', destination: '/help', permanent: false },
      { source: '/:lang/info', destination: '/guide/:lang', permanent: false },
    ]
  },
}
