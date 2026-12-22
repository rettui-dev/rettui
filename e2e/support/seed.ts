// Two rettuis joined over loopback TCP (so nothing leaves this computer),
// with something in every list of the first one's web UI, put there through
// the web API. Names and texts are long on purpose: what a narrow screen
// has to cope with.
import { freePort, type Rettui, startRettui } from './rettui.ts';
import { until } from './until.ts';

export const PEER_NAME = 'Bartholomew Featherstonehaugh of the Northern Ridge Relay';
export const NODE_NAME = 'Northern Ridge community pages, mirrors and weather';
export const HUB_NAME = 'Northern Ridge radio amateurs and hill walkers';
export const ROOM = 'weather-and-trail-reports';
export const UNBROKEN = 'supercalifragilisticexpialidocious'.repeat(4);
export const MESSAGE = `The long way round is washed out, see https://example.org/${UNBROKEN} before you set off`;
export const PAGE_NAME = 'trail-reports-from-the-northern-ridge.mu';
export const PAGE_HEADING = 'Northern Ridge trail reports';
export const REPO_GROUP = 'northern-ridge-volunteers';
export const REPO_NAME = 'weather-station-firmware-and-tools';
export const INTERFACE_NAME = 'Spare radio for the northern ridge';

export interface Seeded {
  app: Rettui;
  peer: Rettui;
  stop(): Promise<void>;
}

interface State {
  lxmf_address: string | null;
  net: { state: string };
  interfaces_online: number;
  interfaces: unknown[];
}
interface Peers {
  peers: { kind: string; name: string | null }[];
}

const state = async (rettui: Rettui): Promise<State> => (await rettui.api('GET', '/state')) as State;
const heard = async (rettui: Rettui): Promise<Peers['peers']> => ((await rettui.api('GET', '/peers')) as Peers).peers;

/** Its address, once it is on the network with its node and hub running. */
async function ready(rettui: Rettui): Promise<{ address: string; node: string; hub: string }> {
  return until('rettui to come up with its node and hub', async () => {
    const [{ lxmf_address, net, interfaces_online }, node, hub] = await Promise.all([
      state(rettui),
      rettui.api('GET', '/node') as Promise<{ status: string; address: string }>,
      rettui.api('GET', '/hub') as Promise<{ status: string; link: string | null }>,
    ]);
    if (net.state !== 'online' || !interfaces_online || !lxmf_address || node.status !== 'running' || !hub.link) return undefined;
    return { address: lxmf_address, node: node.address, hub: hub.link };
  });
}

// Reticulum holds back announces that come close together on a new interface,
// which would leave the two waiting on each other for minutes.
const ALL_ANNOUNCES = '    ingress_control = No\n';

export async function seed(): Promise<Seeded> {
  const port = await freePort();
  const common = { node_enabled: true, hub_enabled: true, git_host_enabled: true };
  const app = await startRettui({
    interfaces: `  [[Here]]\n    type = TCPServerInterface\n    enabled = Yes\n    listen_ip = 127.0.0.1\n    listen_port = ${port}\n${ALL_ANNOUNCES}`,
    settings: common,
  });
  let peer: Rettui | undefined;
  const stop = async (): Promise<void> => {
    try {
      await peer?.stop();
    } finally {
      await app.stop();
    }
  };
  try {
    // The listener first, so the other end connects to it straight away.
    await until('the listening interface', async () => (await state(app)).interfaces_online || undefined);
    peer = await startRettui({
      interfaces: `  [[There]]\n    type = TCPClientInterface\n    enabled = Yes\n    target_host = 127.0.0.1\n    target_port = ${port}\n${ALL_ANNOUNCES}`,
      settings: { ...common, display_name: PEER_NAME, node_name: NODE_NAME, hub_name: HUB_NAME },
    });
    await fill(app, peer);
  } catch (error) {
    await stop();
    throw error;
  }
  return { app, peer, stop };
}

async function fill(app: Rettui, peer: Rettui): Promise<void> {
  const [here, there] = await Promise.all([ready(app), ready(peer)]);

  // Each hears the other, once the listener has the connection (its own
  // interface and the one for the peer).
  await until('the peer to be connected', async () => (await state(app)).interfaces.length > 1 || undefined);
  await Promise.all([app.api('POST', '/announce'), peer.api('POST', '/announce'), peer.api('POST', '/node/announce')]);
  await until('the two to hear each other', async () => {
    const [mine, theirs] = await Promise.all([heard(app), heard(peer)]);
    const has = (peers: Peers['peers'], kind: string, name: string): boolean => peers.some((p) => p.kind === kind && p.name === name);
    return (has(mine, 'lxmf', PEER_NAME) && has(mine, 'nomad', NODE_NAME) && has(theirs, 'lxmf', 'e2e')) || undefined;
  });

  // Messages, both ways, and two games.
  await peer.api('POST', '/conversations', { address: here.address });
  await peer.api('POST', `/conversations/${here.address}/send`, { content: MESSAGE, mode: 'direct' });
  await until('the message to arrive', async () => JSON.stringify(await app.api('GET', '/conversations')).includes(PEER_NAME)
    && JSON.stringify(await app.api('GET', `/conversations/${there.address}`)).includes(UNBROKEN) || undefined);
  await app.api('POST', `/conversations/${there.address}/send`, { content: `Thanks. ${UNBROKEN}`, mode: 'direct' });
  for (const game of ['ttt', 'chess']) await app.api('POST', '/games', { peer: there.address, app: game });

  // A room on the other's hub, joined and talked in from here.
  await peer.api('POST', '/hub/register', { room: ROOM, on: true });
  const { hub } = (await app.api('POST', '/channels', { address: there.hub })) as { hub: string };
  const channel = async (): Promise<{ status: { kind: string }; name: string; rooms: { name: string; joined: boolean }[] } | undefined> =>
    ((await app.api('GET', '/channels')) as { hash: string; status: { kind: string }; name: string; rooms: { name: string; joined: boolean }[] }[])
      .find((h) => h.hash === hub);
  await until('the hub to connect', async () => (await channel())?.status.kind === 'connected' || undefined);
  await app.api('POST', `/channels/${hub}/join`, { room: ROOM });
  await until('the room to be joined', async () => (await channel())?.rooms.some((r) => r.name === ROOM && r.joined) || undefined);
  await app.api('POST', `/channels/${hub}/send`, { room: ROOM, text: MESSAGE });

  // Someone on this one's hub, so it has people to list.
  await app.api('POST', '/hub/register', { room: ROOM, on: true });
  const own = (await peer.api('POST', '/channels', { address: here.hub })) as { hub: string };
  await until('the peer on this hub', async () => ((await app.api('GET', '/hub')) as { people: unknown[] }).people.length || undefined);

  // Pages here and there, one of them saved; repositories; an interface; and
  // something tried in Tools.
  await peer.api('POST', '/node/page', { path: 'index.mu', content: `>${PAGE_HEADING}\n\n${MESSAGE}\n` });
  await app.api('POST', '/node/pages', { name: PAGE_NAME });
  await app.api('POST', '/saved', { url: `${there.node}:/page/index.mu` });
  // The same repository hosted at both ends; the other's is the one kept here,
  // so opening it reads it from a real node. Anyone may do anything with it.
  const repo = `${REPO_GROUP}/${REPO_NAME}`;
  const rngit = async (rettui: Rettui): Promise<string> => until('the rngit node', async () => {
    const { hosted } = (await rettui.api('GET', '/repos')) as { hosted: { state: string; url: string | null } };
    return (hosted.state === 'running' && hosted.url) || undefined;
  });
  const [, theirRngit] = await Promise.all([rngit(app), rngit(peer)]);
  await app.api('POST', '/hosted/new', { name: repo });
  await peer.api('POST', '/hosted/new', { name: repo });
  await peer.api('POST', '/hosted/access', { name: repo, rows: [{ who: 'all', ticks: Array<boolean>(8).fill(true) }] });
  await app.api('POST', '/repos', { url: `${theirRngit}/${repo}` });
  await app.api('POST', '/reticulum/interfaces', { action: 'add', name: INTERFACE_NAME, type: 'AutoInterface' });
  await app.api('POST', `/probe/${there.address}`);
}
