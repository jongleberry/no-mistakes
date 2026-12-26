export default {
  async redirects() {
    return [{ source: '/old/:id', destination: '/fruit/:id', permanent: false }]
  },
  async rewrites() {
    return { beforeFiles: [{ source: '/alias/:id', destination: '/old/:id' }] }
  },
}
