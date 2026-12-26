export default {
  async redirects() {
    return [{ source: '/posts/7', destination: 'https://example.org/archive', permanent: false }]
  },
}
