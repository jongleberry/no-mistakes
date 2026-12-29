import { test } from "@playwright/test"
test.describe.configure({ retries: [{ count: 1, condition: /slow/ }, { count: 3, condition: /timeout/ }] })
test.describe.configure({ retries: [{ count: Number(process.env.RETRY), condition: /timeout/ }] })
