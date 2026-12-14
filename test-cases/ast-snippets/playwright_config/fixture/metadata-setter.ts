const options = { testIdAttribute: 'data-testid' }
const config = {
  testDir: 'browser',
  use: options,
  metadata: {
    options,
    set attribute(value: string) { this.options.testIdAttribute = value },
  },
}
config.metadata.attribute = "data-qa"
export default config
