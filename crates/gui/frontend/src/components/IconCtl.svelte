<script lang="ts">
  /**
   * 图标渲染（对应原版 IconControl 的三选一分支）：
   * - kind=3 Path：内联 SVG（视图盒 1024×1024，原版约定；fill=currentColor 跟随主题）；
   * - kind=2 Img：Base64 → data URI（浏览器对 <img> 的 data URI 会嗅探真实格式）；
   * - kind=1 SegoeMDL2：Linux 无该符号字体（PUA 码位渲染为豆腐块），
   *   诚实降级为钥匙 emoji——内置默认图标均为 Path 类型，此分支只命中迁移旧数据。
   */
  import type { IconDto } from "../lib/api";

  let { icon, size = 24 }: { icon: IconDto; size?: number } = $props();

  function imgSrc(value: string): string {
    return value.startsWith("data:") ? value : `data:image/png;base64,${value}`;
  }
</script>

{#if icon.kind === 3 && icon.value}
  <svg
    class="icon"
    width={size}
    height={size}
    viewBox="0 0 1024 1024"
    aria-hidden="true"
  >
    <path d={icon.value} fill="currentColor" />
  </svg>
{:else if icon.kind === 2 && icon.value}
  <img class="icon" src={imgSrc(icon.value)} width={size} height={size} alt="" />
{:else}
  <span
    class="icon symbol"
    style:font-size="{Math.round(size * 0.72)}px"
    aria-hidden="true"
  >🔑</span>
{/if}

<style>
  .icon {
    flex-shrink: 0;
    display: block;
  }

  .symbol {
    display: flex;
    align-items: center;
    justify-content: center;
    line-height: 1;
  }
</style>
