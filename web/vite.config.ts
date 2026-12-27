import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react()],
  // The page is published in a folder of its host, and not at the top.
  base: "./",
});
