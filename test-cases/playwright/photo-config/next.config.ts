export default {
  async redirects() {
    return [{ source: '/old', destination: '/photo/42', permanent: false }]
  },
  async rewrites() {
    return [{ source: '/alias', destination: '/photo/42' }]
  },
}
