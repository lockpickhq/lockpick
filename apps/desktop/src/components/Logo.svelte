<script lang="ts">
  // The Keyway lockup (apps/site/public/brand/lockup.svg), drawn in currentColor.
  let { height = 18, symbol = false }: { height?: number; symbol?: boolean } = $props();
</script>

{#if symbol}
  <svg viewBox="0 0 24 24" style:height="{height}px" style:width="{height}px" aria-hidden="true">
    <path fill="currentColor" fill-rule="evenodd" d="M1 0H23V24H1Z M7 4H13V11H17V20H11V13H7Z" />
  </svg>
{:else}
  <svg viewBox="0 -1 95.1 20" style:height="{height}px" style:width="{(height * 95.1) / 20}px" role="img" aria-label="Lockpick">
    <g transform="translate(0 -0.6) scale(0.6083)"><path fill="currentColor" fill-rule="evenodd" d="M1 0H23V24H1Z M7 4H13V11H17V20H11V13H7Z" /></g>
    <g fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="butt" transform="translate(20 0)">
      <path d="M1.5 0V14" />
      <g transform="translate(4.80 0)"><circle cx="5" cy="9" r="3.5" /></g>
      <g transform="translate(16.60 0)"><path d="M7.68 6.75A3.5 3.5 0 1 0 7.68 11.25" /></g>
      <g transform="translate(27.40 0)"><path d="M1.5 0V14M8.6 4.4L2.6 9.6M4.6 8L8.9 14" /></g>
      <g transform="translate(38.20 0)"><path d="M1.5 4V18" /><circle cx="6" cy="9" r="3.5" /></g>
      <g transform="translate(50.50 0)"><path d="M1.5 5.5V14" /><rect x="0" y="0" width="3" height="3" stroke="none" fill="currentColor" /></g>
      <g transform="translate(55.30 0)"><path d="M7.68 6.75A3.5 3.5 0 1 0 7.68 11.25" /></g>
      <g transform="translate(66.10 0)"><path d="M1.5 0V14M8.6 4.4L2.6 9.6M4.6 8L8.9 14" /></g>
    </g>
  </svg>
{/if}

<style>
  svg { display: block; flex: none; }
</style>
