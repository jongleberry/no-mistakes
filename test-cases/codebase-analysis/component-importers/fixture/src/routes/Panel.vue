<script lang="ts">
import prefix, { label } from './count.svelte.js'
export const title = prefix + label
</script>

<script setup lang="ts">
import { panel as current } from './count.svelte.js'
import * as helpers from './helpers'
const display = () => helpers.format(current.value)
</script>

<template>{{ display() }}</template>
