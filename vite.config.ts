import { fileURLToPath } from "node:url"
import { unplugin as stylex } from "@stylexjs/unplugin"
import react from "@vitejs/plugin-react"
import { defineConfig } from "vitest/config"

const src = fileURLToPath(new URL("./src", import.meta.url))

export default defineConfig({
  plugins: [
    // Before React's plugin, so StyleX sees the original source.
    stylex.vite({
      aliases: { "@/*": [`${src}/*`] },
      unstable_moduleResolution: { type: "commonJS", rootDir: fileURLToPath(new URL(".", import.meta.url)) },
      // The order is declared at the top of app.css.
      useCSSLayers: { before: ["reset", "base", "components"], prefix: "stylex" },
    }),
    react(),
  ],
  resolve: { alias: { "@": src } },
  clearScreen: false,
  server: { port: 1430, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  // The web views Tauri uses: WebView2 on Windows, WebKit elsewhere.
  // The page is read from the disk, so one large file costs nothing.
  build: { target: ["chrome111", "safari16.4"], chunkSizeWarningLimit: 1500 },
  test: { include: ["src/**/*.test.ts"] },
})
