const config = { basePath: '/docs' }
const pick = config => config.next
export default pick({ next: { ...config } })
