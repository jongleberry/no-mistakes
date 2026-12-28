export const makeOptions = () => ({ baseURL: 'https://example.org/cart/' })

export default function environment() {
  return { baseURL: process.env.BASE }
}
