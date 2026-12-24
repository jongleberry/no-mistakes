module.exports = {
  mutate() {
    const statements = require('./barrel')
    statements.fragment.text = process.env.SQL
  },
}
