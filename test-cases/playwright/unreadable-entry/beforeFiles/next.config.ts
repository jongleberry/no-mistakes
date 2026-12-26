const legacy = [{ source: '/other', destination: '/elsewhere' }]
export default {
  async rewrites() {
    return { beforeFiles: [...legacy] }
  },
}
