import { expect, type Page, test } from "@playwright/test";

const server = (page: Page, id: number) => page.getByRole("button", { name: `Server ${id}:` });
const summary = (page: Page) => page.getByRole("status");

/** Waits for a leader, and returns its number. */
async function leader(page: Page): Promise<number> {
  await expect(summary(page)).toHaveText(/^Server \d leads/, { timeout: 15_000 });
  return Number((await summary(page).textContent())?.match(/\d/)?.[0]);
}

let problems: string[];

test.beforeEach(async ({ page }) => {
  problems = [];
  page.on("pageerror", (error) => problems.push(String(error)));
  page.on("console", (message) => message.type() === "error" && problems.push(message.text()));
  await page.goto("/");
});

test.afterEach(() => expect(problems).toEqual([]));

test("another server takes over from a crashed leader", async ({ page }) => {
  const first = await leader(page);
  await server(page, first).click();
  await expect(server(page, first)).toContainText("Crashed");
  await expect(summary(page)).toHaveText(/^No leader/);

  const second = await leader(page);
  expect(second).not.toBe(first);

  await server(page, first).click();
  await expect(server(page, first)).toContainText("Follower");
  await expect(page.getByRole("listitem").filter({ hasText: `Server ${first} restarted` })).toBeVisible();
});

test("with three of five servers down, nobody can lead", async ({ page }) => {
  const first = await leader(page);
  for (const id of [first, (first + 1) % 5, (first + 2) % 5]) await server(page, id).click();
  await expect(summary(page)).toHaveText(/^Nobody can lead: only 2 of 5/);

  await server(page, first).click();
  await leader(page);
});

test("the same run again goes the same way", async ({ page }) => {
  await leader(page);
  const elected = page.getByRole("listitem").filter({ hasText: "is the leader" });
  const before = await elected.last().textContent();

  await page.getByRole("button", { name: "Same run again" }).click();
  await expect(summary(page)).toHaveText(/^No leader/);
  await leader(page);
  expect(await elected.last().textContent()).toBe(before);
});

test("a new run has another seed", async ({ page }) => {
  await expect(page.getByText("Run 48213,")).toBeVisible();
  await page.getByRole("button", { name: "New run" }).click();
  await expect(page.getByText("Run 48213,")).toBeHidden();
  await leader(page);
});

test("time stands still while paused, and servers can still be crashed", async ({ page }) => {
  const first = await leader(page);
  await page.getByRole("button", { name: "Pause" }).click();
  const clock = page.getByTestId("clock");
  const time = await clock.textContent();
  await page.waitForTimeout(500);
  expect(await clock.textContent()).toBe(time);

  await server(page, first).click();
  await expect(server(page, first)).toContainText("Crashed");
  await page.getByRole("button", { name: "Play" }).click();
  await leader(page);
});

test("it works with a keyboard", async ({ page }) => {
  const first = await leader(page);
  await server(page, first).focus();
  await page.keyboard.press("Enter");
  await expect(server(page, first)).toContainText("Crashed");
});

test("nothing is wider than the screen", async ({ page }) => {
  await leader(page);
  const [content, screen] = await page.evaluate(() => [document.body.scrollWidth, window.innerWidth]);
  expect(content).toBeLessThanOrEqual(screen!);
});
