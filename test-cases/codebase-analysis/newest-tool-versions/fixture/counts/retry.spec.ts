import { test } from "@playwright/test"
test.describe.configure({ retries: [{ count: 1, condition: /slow/ }, { count: 3, condition: /timeout/ }] })
test.describe.configure({ retries: [{ count: Number(process.env.RETRY), condition: /timeout/ }] })
const retries = [{ count: 1, condition: /slow/ }]
if (process.env.CI) retries.push({ count: 5, condition: /./ })
test.describe.configure({ retries })
const rule = { count: 1, condition: /timeout/ }
rule.count = 3
test.describe.configure({ retries: [rule] })
const rules = [{ count: 1, condition: /slow/ }]
rules[0].count = 3
test.describe.configure({ retries: rules })
