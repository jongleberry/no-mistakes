<script lang="ts">
import prefix, { label } from './count.svelte.js'
export const title = prefix + label
</script>

<script setup lang="ts">
import { panel as current } from './count.svelte.js'
import * as helpers from './helpers'
</script>

<template>{{ helpers.format(current.value) }}</template>
