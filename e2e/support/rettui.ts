// Runs the real `rettui --web` for a test, offline: its own data folder and
// Reticulum config, as tests/binary.rs sets them up.
import { type ChildProcess, spawn } from 'node:child_process';
import { once } from 'node:events';
import { existsSync } from 'node:fs';
import { mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { createInterface } from 'node:readline';

const START_TIMEOUT = 30_000;
const STOP_TIMEOUT = 30_000;

const BINARY = process.env['RETTUI_BIN']
  ?? path.resolve(import.meta.dirname, '../../target/debug', process.platform === 'win32' ? 'rettui.exe' : 'rettui');

export interface Options {
  /** The `[interfaces]` section of the Reticulum config: none by default. */
  interfaces?: string;
  /** Settings over the usual offline ones. */
  settings?: Record<string, unknown>;
}

export interface Rettui {
  /** The login link rettui printed. */
  loginLink: string;
  url: string;
  /** A request to the web API, with the token; the reply's JSON. */
  api(method: 'GET' | 'POST', route: string, body?: unknown): Promise<unknown>;
  stop(): Promise<void>;
}

/** A port nothing listens on just now, for a Reticulum interface. */
export async function freePort(): Promise<number> {
  const server = createServer().listen(0, '127.0.0.1');
  await once(server, 'listening');
  const address = server.address();
  if (address === null || typeof address === 'string') throw new Error('no port');
  server.close();
  await once(server, 'close');
  return address.port;
}

/** The login link among what rettui says, once it has said it all. */
function loginLink(child: ChildProcess): Promise<string> {
  const { stdout, stderr } = child;
  if (!stdout || !stderr) throw new Error('rettui was started without pipes');
  return new Promise((resolve, reject) => {
    const said: string[] = [];
    let link: string | undefined;
    const fail = (why: string): void => {
      clearTimeout(timer);
      reject(new Error(`${why}\n${said.join('\n')}`));
    };
    const timer = setTimeout(() => fail('rettui did not start in time'), START_TIMEOUT);
    child.once('error', (error) => fail(`could not run ${BINARY}: ${error.message}`));
    child.once('exit', (code, signal) => fail(`rettui stopped while starting (${code ?? signal})`));
    createInterface({ input: stderr }).on('line', (line) => said.push(line));
    createInterface({ input: stdout }).on('line', (line) => {
      said.push(line);
      link ??= /rettui web UI: (\S+\?token=\w+)/.exec(line)?.[1];
      if (line.includes('Scripts can send the token') && link) {
        clearTimeout(timer);
        resolve(link);
      }
    });
  });
}

export async function startRettui({ interfaces = '', settings = {} }: Options = {}): Promise<Rettui> {
  if (!existsSync(BINARY)) throw new Error(`${BINARY} is missing: run \`cargo build --locked\` first, or set RETTUI_BIN`);
  const dir = await mkdtemp(path.join(tmpdir(), 'rettui-e2e-'));
  const data = path.join(dir, 'data');
  const rns = path.join(dir, 'rns');
  await mkdir(data);
  await mkdir(rns);
  // Cheap destination stamps: at the usual cost a debug build works for many
  // seconds on each before the first announce can leave.
  await writeFile(
    path.join(rns, 'config'),
    '[reticulum]\n  enable_transport = No\n  share_instance = No\n  panic_on_interface_error = No\n\n'
      + `[logging]\n  loglevel = 2\n\n[stamps]\n  destination_cost = 8\n  destination_value = 8\n\n[interfaces]\n${interfaces}`,
  );
  // No update checks, and no Getting started guide over the page.
  await writeFile(path.join(data, 'settings.json'), JSON.stringify({ update_check: false, welcomed: true, display_name: 'e2e', ...settings }));

  // Port 0: rettui picks one and says which, so tests can't collide.
  const child = spawn(BINARY, ['--web', '127.0.0.1:0', '--data-dir', data, '--rns-config', rns], { stdio: ['ignore', 'pipe', 'pipe'] });
  // Nor left running if the test's worker ends without stopping it.
  const orphan = (): void => {
    child.kill('SIGKILL');
  };
  process.once('exit', orphan);
  const stop = async (): Promise<void> => {
    process.removeListener('exit', orphan);
    if (child.pid !== undefined && child.exitCode === null && child.signalCode === null) {
      const exited = once(child, 'exit');
      child.kill('SIGTERM');
      const force = setTimeout(() => child.kill('SIGKILL'), STOP_TIMEOUT);
      await exited;
      clearTimeout(force);
    }
    await rm(dir, { recursive: true, force: true, maxRetries: 5 });
  };

  let link: string;
  try {
    link = await loginLink(child);
  } catch (error) {
    await stop();
    throw error;
  }
  const url = new URL(link);
  const token = url.searchParams.get('token') ?? '';
  return {
    loginLink: link,
    url: url.origin,
    async api(method, route, body) {
      const response = await fetch(`${url.origin}/api${route}`, {
        method,
        headers: { Authorization: `Bearer ${token}`, ...(body === undefined ? {} : { 'Content-Type': 'application/json' }) },
        ...(body === undefined ? {} : { body: JSON.stringify(body) }),
      });
      const text = await response.text();
      if (!response.ok) throw new Error(`${method} /api${route}: ${response.status} ${text}`);
      return JSON.parse(text) as unknown;
    },
    stop,
  };
}
