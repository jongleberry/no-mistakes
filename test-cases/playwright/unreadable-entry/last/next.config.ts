const legacy = [{ source: '/other', destination: '/elsewhere', permanent: false }]
export default {
  async redirects() {
    return [{ source: '/old/:id', destination: '/photo/:id', permanent: false }, ...legacy]
  },
}
