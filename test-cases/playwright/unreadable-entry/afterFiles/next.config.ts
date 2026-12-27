const legacy = [{ source: '/other', destination: '/elsewhere' }]
export default {
  async rewrites() {
    return { afterFiles: [...legacy] }
  },
}
