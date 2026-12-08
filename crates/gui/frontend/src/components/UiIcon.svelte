<script lang="ts">
  /** 通用 24×24 线性图标（替代 Linux 缺失的 Segoe MDL2 字形）。 */
  import { UI_ICONS } from "../lib/icons";

  let { name, size = 16 }: { name: string; size?: number } = $props();
</script>

<svg
  class="ui-icon"
  width={size}
  height={size}
  viewBox="0 0 24 24"
  aria-hidden="true"
>
  <path d={UI_ICONS[name] ?? ""} fill="currentColor" />
</svg>

<style>
  .ui-icon {
    display: block;
    flex-shrink: 0;
  }
</style>
