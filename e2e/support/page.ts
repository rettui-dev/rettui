// Watching the page for what went wrong, and waiting for it to finish.
import { expect, type Page, type Request } from '@playwright/test';

export interface Watched {
  /** Page errors, console errors and warnings, and error notices so far. */
  problems: string[];
  /** Until the web API has answered everything asked of it, and the page has drawn. */
  settled(): Promise<void>;
}

export async function watch(page: Page): Promise<Watched> {
  const problems: string[] = [];
  page.on('pageerror', (error) => problems.push(`page error: ${error.stack ?? error.message}`));
  // Warnings too: app.js reports a section that failed to update as one.
  page.on('console', (message) => {
    if (message.type() === 'error' || message.type() === 'warning') {
      problems.push(`console ${message.type()}: ${message.text()} (${message.location().url}:${message.location().lineNumber})`);
    }
  });
  // An action that failed says so in a notice, which soon goes again.
  await page.addInitScript(() => {
    new MutationObserver((changes) => {
      for (const node of changes.flatMap((change) => [...change.addedNodes])) {
        if (node instanceof HTMLElement && node.matches('.toast.error')) console.error(`error notice: ${node.textContent}`);
      }
    }).observe(document, { childList: true, subtree: true });
  });

  const asked = new Set<Request>();
  page.on('request', (request) => {
    // The live updates stay open.
    const { pathname } = new URL(request.url());
    if (pathname.startsWith('/api/') && pathname !== '/api/events') asked.add(request);
  });
  page.on('requestfinished', (request) => asked.delete(request));
  page.on('requestfailed', (request) => asked.delete(request));

  return {
    problems,
    async settled() {
      // Again if a live update asked for more while the page was drawing.
      do {
        await expect.poll(() => asked.size, { message: 'requests still unanswered' }).toBe(0);
        // What came back is drawn by the next frame but one.
        await page.evaluate(() => new Promise((drawn) => requestAnimationFrame(() => requestAnimationFrame(drawn))));
      } while (asked.size > 0);
    },
  };
}

/** The login link opened, and the page ready to be clicked. */
export async function signIn(page: Page, loginLink: string): Promise<void> {
  await page.goto(loginLink);
}
