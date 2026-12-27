import { test } from '@playwright/test'

function update(node, key, value) {
  node = node.left
  node = node.right
  node[key] = value
}

test('tree', async ({ page }) => {
  update({ left: { right: {} } }, 'label', 'leaf')
  await page.goto('tools')
})
