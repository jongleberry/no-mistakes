<script context="module" lang="ts">
export const moduleFlag = true;
</script>
<script lang="ts">
export const label = moduleFlag ? "on" : "off";
</script>
<p>{label}</p>
