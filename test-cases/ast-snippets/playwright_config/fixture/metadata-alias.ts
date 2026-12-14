const options = { testIdAttribute: 'data-testid' }
const config = {
  testDir: 'browser',
  use: options,
  metadata: {
    options,
    set attribute(value: string) { this.options.testIdAttribute = value },
  },
}
const alias = config.metadata
alias["attribute"] = "data-qa"
export default config
