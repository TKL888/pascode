import { vitePreprocess } from "@sveltejs/vite-plugin-svelte";

export default {
  // vitePreprocess 负责 .svelte 内 <script lang="ts"> 的转译（类型检查由 svelte-check 承担）。
  preprocess: vitePreprocess(),
};
