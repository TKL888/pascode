<script lang="ts">
  /**
   * 原版 BackSvg：12 个强调色半透明“山峰”三角形，UniformToFill 底部对齐；
   * 右下角固定“主题跟随系统”提示（FontSize 12 / Opacity 0.3）。
   */
  const TRIANGLES: { d: string; opacity: number }[] = [
    { d: "M 957 450 539 900 1396 900", opacity: 0.22 },
    { d: "M 957 450 872.9 900 1396 900", opacity: 0.3 },
    { d: "M -60 900 398 662 816 900", opacity: 0.16 },
    { d: "M 337 900 398 662 816 900", opacity: 0.24 },
    { d: "M 1203 546 1552 900 876 900", opacity: 0.2 },
    { d: "M 1203 546 1552 900 1162 900", opacity: 0.28 },
    { d: "M 641 695 886 900 367 900", opacity: 0.22 },
    { d: "M 587 900 641 695 886 900", opacity: 0.3 },
    { d: "M 1710 900 1401 632 1096 900", opacity: 0.15 },
    { d: "M 1710 900 1401 632 1365 900", opacity: 0.23 },
    { d: "M 1210 900 971 687 725 900", opacity: 0.1 },
    { d: "M 943 900 1210 900 971 687", opacity: 0.18 },
  ];
</script>

<div class="back-svg" aria-hidden="true">
  <svg viewBox="0 0 1600 900" preserveAspectRatio="xMidYMax slice">
    {#each TRIANGLES as tri}
      <path d={tri.d} fill="var(--accent)" fill-opacity={tri.opacity} />
    {/each}
  </svg>
  <span class="follow-hint">主题跟随系统</span>
</div>

<style>
  .back-svg {
    position: absolute;
    inset: 0;
    overflow: hidden;
    pointer-events: none;
    z-index: 0;
  }

  .back-svg svg {
    width: 100%;
    height: 100%;
    display: block;
  }

  .follow-hint {
    position: absolute;
    right: 20px;
    bottom: 10px;
    font-size: 12px;
    color: var(--text);
    opacity: 0.3;
    pointer-events: none;
  }
</style>
