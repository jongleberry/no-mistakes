const legacy = [{ source: '/other', destination: '/elsewhere' }]
export default {
  async rewrites() {
    return { fallback: [...legacy] }
  },
}
