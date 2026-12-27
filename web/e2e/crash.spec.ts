import { expect, type Locator, type Page, test } from "@playwright/test";

const server = (page: Page, id: number) => page.getByRole("button", { name: `Server ${id}:` });
const summary = (page: Page) => page.getByRole("status", { name: "The cluster" });
const answer = (page: Page) => page.getByRole("status", { name: "Your answer" });

/** Waits for a leader, and returns its number. */
async function leader(page: Page): Promise<number> {
  await expect(summary(page)).toHaveText(/^Server \d is the leader/, { timeout: 15_000 });
  return Number((await summary(page).textContent())?.match(/\d/)?.[0]);
}

let problems: string[];

test.beforeEach(async ({ page }) => {
  problems = [];
  page.on("pageerror", (error) => problems.push(String(error)));
  page.on("console", (message) => message.type() === "error" && problems.push(message.text()));
  await page.goto("./");
  await page.getByText("More to try").click();
  await expect(page.getByLabel("Slow when it matters")).toBeChecked();
  // The test of the guide goes back to the speed that visitors start with.
  await page.getByLabel("Normal").check();
});

test.afterEach(() => expect(problems).toEqual([]));

test("following the guide shows that the money survives", async ({ page }) => {
  const advice = page.getByRole("status", { name: "What to do" });
  const next = page.locator(".next");
  // The guide must be enough on its own: no settings, and only what it points at is clicked.
  await page.getByLabel("Slow when it matters").check();
  await page.getByText("More to try").click();
  for (const step of ["Save some money", "Kill the leader", "Is it still there?"]) {
    await expect(page.locator('[aria-current="step"]')).toHaveText(step, { timeout: 20_000 });
    await expect(next).toHaveCount(1, { timeout: 20_000 });
    await next.click();
  }
  await expect(advice).toHaveText(/^The leader died, and your money is still there/, { timeout: 20_000 });
  await expect(answer(page)).toHaveText("You were told: the balance is 100.");
  await expect(page.getByLabel("done")).toHaveCount(3);
});

test("going back in time takes the guide back too", async ({ page }) => {
  await leader(page);
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByLabel("done")).toHaveCount(1, { timeout: 15_000 });
  await drag(page.getByRole("slider", { name: "Time" }), 0.5);
  await expect(page.getByLabel("done")).toHaveCount(0);
});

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

test("starting over goes the same way", async ({ page }) => {
  await leader(page);
  const elected = page.getByRole("listitem").filter({ hasText: "is the leader" });
  const before = await elected.last().textContent();

  await page.getByRole("button", { name: "Start over" }).click();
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

test("a saved balance is still there after the leader crashes", async ({ page }) => {
  await page.getByRole("textbox", { name: "Balance" }).fill("250");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(answer(page)).toHaveText("You were told: saved.", { timeout: 15_000 });

  const first = await leader(page);
  await server(page, first).click();
  // A crash destroys what's in memory, and not what's on disk.
  await expect(server(page, first)).toHaveAccessibleName(/Crashed.*balance 250 on disk/);

  await page.getByRole("button", { name: "Read" }).click();
  await expect(answer(page)).toHaveText("Waiting for an answer…");
  await expect(answer(page)).toHaveText("You were told: the balance is 250.", { timeout: 15_000 });
});

test("only whole numbers can be saved", async ({ page }) => {
  await page.getByRole("textbox", { name: "Balance" }).fill("lots");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(answer(page)).toHaveText("Nothing saved yet.");
});

/** Moves a slider, as dragging it does. */
async function drag(slider: Locator, value: number) {
  await slider.fill(String(value));
}

test("going back in time brings back the crashed leader, and playing crashes it again", async ({ page }) => {
  const first = await leader(page);
  // The clock shows tenths of a second, so without this it could name a moment just before the election.
  await page.waitForTimeout(300);
  const before = Number((await page.getByTestId("clock").textContent())?.replace(" s", ""));
  await page.waitForTimeout(300);
  await server(page, first).click();
  await expect(summary(page)).not.toContainText(`Server ${first} is the leader`);
  const second = await leader(page);

  const time = page.getByRole("slider", { name: "Time" });
  const crashed = page.getByRole("listitem").filter({ hasText: `Server ${first} crashed` });
  await expect(crashed).toBeVisible();
  const when = await crashed.textContent();
  await drag(time, before);
  await expect(summary(page)).toHaveText(`Server ${first} is the leader.`);
  await expect(crashed).toBeHidden();
  await expect(page.getByText("You're in the past.")).toBeVisible();

  await page.getByRole("button", { name: "Play" }).click();
  await expect(crashed).toBeVisible();
  expect(await crashed.textContent()).toBe(when);
  expect(await leader(page)).toBe(second);
  await expect(page.getByText("Drag to go back in time, as in a video.")).toBeVisible();
});

test("doing something new in the past changes what follows", async ({ page }) => {
  const first = await leader(page);
  await server(page, first).click();
  await expect(server(page, first)).toContainText("Crashed");
  const time = page.getByRole("slider", { name: "Time" });
  await drag(time, 1);
  await expect(summary(page)).toHaveText(/^No leader/);
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("You're in the past.")).toBeHidden();

  await page.getByRole("button", { name: "Play" }).click();
  await expect(answer(page)).toHaveText("You were told: saved.", { timeout: 15_000 });
  await expect(server(page, first)).not.toContainText("Crashed");
});

test("a leader that is cut off is replaced, and steps down when it's back", async ({ page }) => {
  const first = await leader(page);
  await page.getByLabel("cut its connection").check();
  await server(page, first).click();
  await expect(server(page, first)).toHaveAccessibleName(/cut off/);
  await expect(summary(page)).toHaveText(new RegExp(`^Server ${first} still believes`));

  const second = await leader(page);
  expect(second).not.toBe(first);
  await expect(server(page, first)).toContainText("Leader");
  await server(page, first).click();
  await expect(server(page, first)).toContainText("Follower");
});

test("messages can be followed in slow motion", async ({ page }) => {
  await leader(page);
  await page.getByLabel("50× slower").check();
  const beat = page.locator('.ring [data-kind="Heartbeat"][data-lost="false"]').first();
  await expect(beat).toBeAttached({ timeout: 20_000 });
  const before = await beat.getAttribute("transform");
  await expect(beat).not.toHaveAttribute("transform", before!);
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

test("a link shows someone else exactly the same run", async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  const first = await leader(page);
  await page.getByRole("button", { name: "Save" }).click();
  await expect(answer(page)).toHaveText("You were told: saved.", { timeout: 15_000 });
  await server(page, first).click();
  await expect(summary(page)).not.toContainText(`Server ${first} is the leader`);
  await leader(page);
  await page.getByRole("button", { name: "Pause" }).click();
  const happened = await page.getByRole("region", { name: "What happened" }).getByRole("listitem").allTextContents();

  await page.getByRole("button", { name: "Copy link" }).click();
  await expect(page.getByText("Link copied.")).toBeVisible();
  const link = await page.evaluate(() => navigator.clipboard.readText());
  expect(link).toBe(page.url());

  const other = await context.newPage();
  await other.goto(link);
  await other.getByText("More to try").click();
  await other.getByLabel("Normal").check();
  await expect(other.getByText("You're watching something that already happened.")).toBeVisible();
  const log = other.getByRole("region", { name: "What happened" }).getByRole("listitem");
  await expect
    .poll(async () => (await log.allTextContents()).slice(-happened.length), { timeout: 20_000 })
    .toEqual(happened);
  await expect(other.getByRole("alert")).toBeHidden();
});

test("a damaged link says so, and the page works", async ({ page }) => {
  // Only the part behind the "#" changes, as when someone opens a link in the same tab.
  await page.goto("./#run=48213.15");
  await expect(page.getByRole("alert")).toContainText("That link is damaged");
  await leader(page);
  await page.getByRole("button", { name: "Start over" }).click();
  await expect(page.getByRole("alert")).toBeHidden();
  expect(new URL(page.url()).hash).toBe("");
});
