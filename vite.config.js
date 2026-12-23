import { defineConfig } from "vite";
import { sveltekit } from "@sveltejs/kit/vite";
import tailwindcss from "@tailwindcss/vite";

// @ts-expect-error process is a nodejs global
const host = process.env.TAURI_DEV_HOST;

// https://vitejs.dev/config/
export default defineConfig(async () => ({
  plugins: [sveltekit(), tailwindcss(), {
    name: 'bundled-license-inputs',
    /**
     * @param {import("vite").Rollup.OutputOptions} options
     * @param {import("vite").Rollup.OutputBundle} bundle
     */
    generateBundle(options, bundle) {
      // SSR modules are not shipped by adapter-static.
      // @ts-expect-error process is available in the build environment
      if (!process.env.TEXTPAD_LICENSE_AUDIT || !options.dir?.includes('/client')) return;
      const ids = new Set();
      for (const item of Object.values(bundle)) {
        if (item.type === 'chunk') for (const id of Object.keys(item.modules)) ids.add(id);
      }
      this.emitFile({ type: 'asset', fileName: 'license-modules.json', source: JSON.stringify([...ids].sort()) });
    },
  }],
  build: { modulePreload: { polyfill: false } },

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
  // Ace expects a global object.
  define: {
    global: 'globalThis',
  },
}));
