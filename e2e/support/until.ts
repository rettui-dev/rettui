// Waiting for the two rettuis of a test to reach a state, by asking them.
import { setTimeout as sleep } from 'node:timers/promises';

const TIMEOUT = 60_000;
const POLL = 100;

/** `check` asked until it gives something other than undefined. */
export async function until<T>(what: string, check: () => Promise<T | undefined>): Promise<T> {
  const deadline = Date.now() + TIMEOUT;
  let failed: unknown;
  while (Date.now() < deadline) {
    try {
      const value = await check();
      if (value !== undefined) return value;
    } catch (error) {
      failed = error;
    }
    await sleep(POLL);
  }
  throw new Error(`timed out waiting for ${what}`, { cause: failed });
}
