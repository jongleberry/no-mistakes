<script module lang="ts">
  import { label as title } from './count.svelte.js'
</script>

<script lang="ts">
  import prefix, { counter } from './count.svelte.js'
  import * as helpers from './helpers'
  const display = () => helpers.format(counter.value)
</script>

<p>{title} {prefix} {display()}</p>
