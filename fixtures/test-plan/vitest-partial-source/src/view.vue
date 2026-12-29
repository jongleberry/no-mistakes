<script setup lang="ts">
import { label } from "./helper"

if (import.meta.vitest) {
  const { expect, test } = import.meta.vitest
  test("button text", () => expect(label).toBe("Open"))
}
</script>

<template><button>{{ label }}</button></template>
