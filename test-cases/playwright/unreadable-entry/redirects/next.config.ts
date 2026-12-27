const legacy = [{ source: '/other', destination: '/elsewhere', permanent: false }]
export default {
  async redirects() {
    return [...legacy, { source: '/old/:id', destination: '/photo/:id', permanent: false }]
  },
}
