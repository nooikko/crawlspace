import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";

export default defineConfig({
	plugins: [svelte()],
	clearScreen: false,
	server: {
		port: 1421,
		strictPort: true,
		watch: { ignored: ["**/src-tauri/**"] },
	},
	build: { target: "safari16", outDir: "dist", emptyOutDir: true },
});
