import { expect, type Page, test } from '@playwright/test';
import { signIn, watch } from '../support/page.ts';
import { INTERFACE_NAME, NODE_NAME, PAGE_NAME, PEER_NAME, REPO_NAME, ROOM, seed, type Seeded, UNBROKEN } from '../support/seed.ts';

test.use({ viewport: { width: 1280, height: 800 } });

let seeded: Seeded | undefined;
function app(): Seeded['app'] {
  if (!seeded) throw new Error('not seeded');
  return seeded.app;
}
test.beforeEach(async () => {
  seeded = await seed();
});
test.afterEach(async () => {
  await seeded?.stop();
  seeded = undefined;
});

// Every section in the sidebar, and something each shows once its data is in.
const SECTIONS: [title: string, shows: (page: Page) => ReturnType<Page['locator']>][] = [
  ['Messages', (page) => page.getByRole('main').getByText(`Thanks. ${UNBROKEN}`, { exact: true })],
  ['Games', (page) => page.getByRole('main').getByRole('heading', { name: `with ${PEER_NAME}` })],
  ['Channels', (page) => page.getByRole('main').getByText(`# ${ROOM}`, { exact: true })],
  ['Network', (page) => page.getByRole('main').getByRole('cell', { name: NODE_NAME })],
  ['Browser', (page) => page.getByRole('main').getByText(NODE_NAME).first()],
  ['Node', (page) => page.getByRole('main').getByText(PAGE_NAME)],
  ['Status', (page) => page.getByRole('main').getByText('LXMF address', { exact: true })],
  ['Reticulum', (page) => page.getByRole('main').getByText(INTERFACE_NAME)],
  ['Hub', (page) => page.getByRole('main').getByText(`Registered ${ROOM}`)],
  ['Repos', (page) => page.getByRole('main').getByText(REPO_NAME).first()],
  ['Tools', (page) => page.getByRole('main').getByText('listens on port')],
];

test('the login link signs in, and every section opens without an error', async ({ page }) => {
  const watched = await watch(page);
  await signIn(page, app().loginLink);
  // Signed in: the token is out of the address, and the app is up.
  await expect(page).not.toHaveURL(/token=/);
  const tabs = page.locator('#tabs').getByRole('button');
  await expect(tabs).toHaveCount(SECTIONS.length);

  for (const [title, shows] of SECTIONS) {
    await test.step(title, async () => {
      const tab = page.locator('#tabs').getByTitle(title, { exact: true });
      await tab.click();
      await expect(tab).toHaveAttribute('aria-current', 'true');
      await expect(shows(page)).toBeVisible();
      await watched.settled();
      expect(watched.problems).toEqual([]);
    });
  }

  // And a reload is still signed in.
  await page.reload();
  await expect(tabs).toHaveCount(SECTIONS.length);
  await watched.settled();
  expect(watched.problems).toEqual([]);
  await page.close();
});
