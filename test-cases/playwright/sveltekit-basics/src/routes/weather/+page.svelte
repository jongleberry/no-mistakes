<script lang="ts">import Badge from "../../lib/Badge.svelte"; let { data } = $props();</script><Badge value={data.degrees} /><a href="/">{data.degrees}</a>
