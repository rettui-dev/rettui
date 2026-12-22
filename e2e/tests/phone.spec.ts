import { devices, expect, type Locator, type Page, test } from '@playwright/test';
import { layoutProblems } from '../support/layout.ts';
import { signIn, type Watched, watch } from '../support/page.ts';
import {
  HUB_NAME, INTERFACE_NAME, NODE_NAME, PAGE_HEADING, PAGE_NAME, PEER_NAME, REPO_GROUP, REPO_NAME, ROOM, seed, type Seeded, UNBROKEN,
} from '../support/seed.ts';

const { viewport, userAgent, deviceScaleFactor } = devices['Pixel 7'];
test.use({ viewport, userAgent, deviceScaleFactor, isMobile: true, hasTouch: true, contextOptions: { reducedMotion: 'reduce' } });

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

/** The bar at the bottom has these; the rest are under More. */
const BAR = ['Messages', 'Channels', 'Games', 'Browser'];

async function open(page: Page, title: string): Promise<void> {
  const bar = page.locator('#bottombar');
  if (BAR.includes(title)) {
    await bar.getByTitle(title, { exact: true }).tap();
  } else {
    await bar.getByTitle('More', { exact: true }).tap();
    await page.getByRole('menuitemradio', { name: title }).tap();
  }
  await expect(page.locator('#appbar-title')).toHaveText(title);
}

/** Nothing wrong with the screen as it is, once it has its data. */
async function fits(page: Page, watched: Watched, what: string): Promise<void> {
  await watched.settled();
  expect.soft(await layoutProblems(page), what).toEqual([]);
  expect(watched.problems, what).toEqual([]);
}

test('on a phone every section and what its lists open fit the screen, and back returns', async ({ page }) => {
  const watched = await watch(page);
  await signIn(page, app().loginLink);
  const main = page.getByRole('main');
  const list = main.locator('.view > .side');
  const pane = main.locator('.view > .pane-main');
  const back = page.getByRole('banner').getByRole('button', { name: 'Back' });
  const row = (text: string | RegExp): Locator => list.locator('.list-item').filter({ hasText: text });

  /** A list's row opened in the list's place, and back to the list. */
  async function visit(what: string, item: Locator, shows: Locator, goBack = () => back.tap()): Promise<void> {
    await test.step(what, async () => {
      await item.tap();
      await expect(shows).toBeVisible();
      await expect(list).toBeHidden();
      await fits(page, watched, what);
      await goBack();
      await expect(list).toBeVisible();
      await expect(pane).toBeHidden();
    });
  }
  async function section(title: string, shows: Locator): Promise<void> {
    await open(page, title);
    await expect(shows).toBeVisible();
    await fits(page, watched, title);
  }

  await section('Messages', row(PEER_NAME));
  await visit('a conversation', row(PEER_NAME), pane.getByText(`Thanks. ${UNBROKEN}`, { exact: true }));
  // The phone's own back button does the same.
  await visit('a conversation, left by the phone', row(PEER_NAME), pane.getByText(`Thanks. ${UNBROKEN}`, { exact: true }),
    async () => { await page.goBack(); });

  await section('Channels', row(ROOM));
  await visit('a hub', row(HUB_NAME), pane.getByText('reconnect automatically'));
  // A room goes one deeper: its members, and back up a pane at a time.
  await test.step('a room and its members', async () => {
    const members = main.locator('.view > .members');
    await row(ROOM).tap();
    await expect(pane.getByText('before you set off')).toBeVisible();
    await fits(page, watched, 'a room');
    await pane.getByRole('button', { name: /^Members \d/ }).tap();
    await expect(members.getByText('e2e')).toBeVisible();
    await expect(pane).toBeHidden();
    await fits(page, watched, 'the members of a room');
    await back.tap();
    await expect(pane).toBeVisible();
    await back.tap();
    await expect(list).toBeVisible();
    await expect(pane).toBeHidden();
  });

  await section('Games', row('Chess'));
  for (const game of ['Chess', 'Tic-Tac-Toe']) {
    await visit(game, row(game), pane.getByRole('heading', { name: `${game} with ${PEER_NAME}` }));
  }

  await section('Browser', row(NODE_NAME));
  await visit('a saved page', row(NODE_NAME), pane.getByText(PAGE_HEADING));
  await list.getByRole('button', { name: /^Nodes/ }).tap();
  await visit("a node's page", row(NODE_NAME), pane.getByText(PAGE_HEADING));

  // No panes: the list is the section.
  await section('Network', main.getByRole('cell', { name: NODE_NAME }));
  await expect(main.getByRole('cell', { name: PEER_NAME })).toBeVisible();

  await section('Node', row(PAGE_NAME));
  for (const name of ['index.mu', PAGE_NAME]) {
    await visit(name, row(name), pane.getByRole('toolbar', { name: 'Formatting' }));
  }

  await section('Status', main.getByText('LXMF address', { exact: true }));
  const groups = main.locator('.settings-groups').getByRole('button');
  await expect(groups.first()).toBeVisible();
  for (const group of await groups.all()) {
    const what = `Settings, ${await group.innerText()}`;
    await group.tap();
    await fits(page, watched, what);
  }

  await section('Reticulum', row(INTERFACE_NAME));
  await visit('the general options', row(/^Reticulum$/), pane.getByText('Transport node', { exact: true }));
  await visit('an interface', row(INTERFACE_NAME), pane.getByRole('heading', { name: INTERFACE_NAME }));
  await visit('the config as text', row('Edit as text'), pane.locator('textarea.rns-text'));

  await section('Hub', main.getByRole('button', { name: 'People and rooms' }));
  await main.getByRole('button', { name: 'People and rooms' }).tap();
  for (const [tab, item, shows] of [['People', PEER_NAME.slice(0, 20), /← People/], ['Rooms', ROOM, /← Rooms/]] as const) {
    await test.step(`the hub's ${tab}`, async () => {
      await pane.getByRole('button', { name: new RegExp(`^${tab} \\d`) }).tap();
      const entry = pane.locator('.list-item').filter({ hasText: item });
      await expect(entry).toBeVisible();
      await fits(page, watched, tab);
      await entry.tap();
      const up = pane.getByRole('button', { name: shows });
      await expect(up).toBeVisible();
      await fits(page, watched, `one of the ${tab}`);
      await up.tap();
      await expect(entry).toBeVisible();
    });
  }
  await back.tap();
  await expect(main.getByRole('button', { name: 'People and rooms' })).toBeVisible();

  await section('Repos', row(REPO_NAME));
  await visit('the repositories hosted here', row('Hosted here'), pane.getByText(`${REPO_GROUP}/${REPO_NAME}`));
  await visit('a repository kept', row(REPO_NAME), pane.getByRole('button', { name: 'Releases' }));

  await section('Tools', main.getByText('listens on port'));
  await page.close();
});
