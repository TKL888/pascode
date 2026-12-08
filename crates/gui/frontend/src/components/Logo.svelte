<script lang="ts">
  /** 原版 Logo：32×32 矢量（Viewbox Padding=2、Opacity 0.7），9 段彩色 Path。 */
  import { LOGO_PATHS } from "../lib/icons";

  let { size = 32 }: { size?: number } = $props();
</script>

<span class="logo" style:width="{size}px" style:height="{size}px">
  <svg viewBox="0 0 1024 1024" aria-hidden="true">
    {#each LOGO_PATHS as p}
      <path d={p.d} fill={p.fill} />
    {/each}
  </svg>
</span>

<style>
  .logo {
    display: inline-flex;
    padding: 2px;
    opacity: 0.7;
    flex-shrink: 0;
  }

  .logo svg {
    width: 100%;
    height: 100%;
    display: block;
  }
</style>
