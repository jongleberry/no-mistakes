export default function makeUse() {
  const nested = () => { return dynamic() }
  return { storageState: { cookies: [], origins: [] } }
}
