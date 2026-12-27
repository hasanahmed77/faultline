import { defineConfig, devices } from "@playwright/test";

const port = 4173;
// GitHub Pages puts the page in a folder too.
const folder = "/faultline/";

export default defineConfig({
  testDir: "e2e",
  fullyParallel: true,
  forbidOnly: Boolean(process.env.CI),
  use: { baseURL: `http://localhost:${port}${folder}`, channel: "chrome" },
  projects: [
    { name: "computer", use: { ...devices["Desktop Chrome"], channel: "chrome" } },
    { name: "phone", use: { ...devices["Pixel 7"], channel: "chrome" } },
  ],
  // Tests the built page, the way visitors get it. Run `npm run build` first.
  webServer: { command: `npm run preview -- --port ${port} --strictPort --base ${folder}`, port },
});
