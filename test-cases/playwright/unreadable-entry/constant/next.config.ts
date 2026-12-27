const source = '/other'
export default {
  async redirects() {
    return [{ source, destination: '/elsewhere', permanent: false }]
  },
}
