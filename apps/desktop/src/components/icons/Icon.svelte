<script lang="ts">
  // One icon from paths.ts. Decorative by default (aria-hidden): the button or link
  // next to it carries the name. Pass `label` only when the icon stands alone.
  import { icons, type IconName } from "./paths";

  let { name, size = 16, label }: { name: IconName; size?: 16 | 20; label?: string } = $props();
</script>

<svg
  class="icon"
  viewBox="0 0 16 16"
  width={size}
  height={size}
  fill="none"
  stroke="currentColor"
  stroke-width="1.5"
  stroke-linecap="square"
  stroke-linejoin="miter"
  role={label ? "img" : undefined}
  aria-label={label}
  aria-hidden={label ? undefined : "true"}
  focusable="false"
>
  <path d={icons[name]} pathLength="1" vector-effect="non-scaling-stroke" />
</svg>

<style>
  .icon { display: block; flex: none; }
</style>
