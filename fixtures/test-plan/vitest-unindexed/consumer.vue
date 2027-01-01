<script setup lang="ts">
import './ordinary.test'
if (import.meta.vitest) {
  const { test, expect } = import.meta.vitest
  test('consumer', () => expect(true).toBe(true))
}
</script>
