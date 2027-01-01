const options = function () {
  function nested() { return dynamic() }
  return { storageState: { cookies: [], origins: [] } }
}
export default options
