/**
 * 把主题/字体设置写入 <html>。
 *
 * - 主题：`system` = 移除 `data-theme`（回落 prefers-color-scheme）；
 *   `light`/`dark` = 写 `data-theme`（theme.css 的手动覆盖变量块生效）。
 * - 字体：在 documentElement 上内联覆盖 `--font-ui`（内联样式优先于
 *   theme.css 的 `:root` 规则）；`system` = 移除内联覆盖，回到主题变量。
 */
import type { AppSettingsDto } from "./api";

export function applyAppearance(settings: AppSettingsDto): void {
  const root = document.documentElement;

  if (settings.theme === "system") {
    delete root.dataset.theme;
  } else {
    root.dataset.theme = settings.theme;
  }

  switch (settings.font) {
    case "serif":
      root.style.setProperty(
        "--font-ui",
        'Georgia, "Noto Serif CJK SC", "Source Han Serif SC", serif',
      );
      break;
    case "mono":
      root.style.setProperty(
        "--font-ui",
        '"Cascadia Mono", "JetBrains Mono", "Noto Sans Mono CJK SC", monospace',
      );
      break;
    default:
      // 系统默认：移除内联覆盖，theme.css 的 :root --font-ui 生效。
      root.style.removeProperty("--font-ui");
      break;
  }
}
