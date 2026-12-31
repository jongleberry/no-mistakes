<script module lang="ts">
  import { label as title } from './count.svelte.js'
</script>

<script lang="ts">
  import prefix, { counter } from './count.svelte.js'
  import * as helpers from './helpers'
</script>

<p>{title} {prefix} {helpers.format(counter.value)}</p>
