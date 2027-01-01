<script lang="ts">
export interface Item {
  id: string;
}
</script>
<script setup lang="ts" generic="T extends Item">
export const pick = (item: T): string => item.id;
</script>
<template><div>{{ pick }}</div></template>
