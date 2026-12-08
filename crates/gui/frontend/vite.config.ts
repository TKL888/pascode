import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

// Tauri 约定：固定端口 1420、严格占用；远程开发时由 TAURI_DEV_HOST 指定。
const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    watch: {
      // 忽略 Rust 侧与构建产物，避免触发前端重载循环。
      ignored: ["**/target/**", "**/dist/**"],
    },
  },
  build: {
    target: "es2022",
    // Tauri 桌面 webview 基线；不出 sourcemap 进 production bundle。
    sourcemap: false,
  },
});
