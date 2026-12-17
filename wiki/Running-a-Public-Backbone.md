# Running a public backbone (advanced)

How to run a small public Reticulum entry point made of several rettui
nodes: one address that visitors connect to, a private IFAC-protected mesh
between your nodes over WireGuard, and gentle links out to the public network.

This is a guide for people who already run a node. Read
[Deploying a Node](Deploying-a-Node) and
[Hosting a Node](Hosting-a-Node#a-public-node-with-no-ui) first. The config
keys, flags, settings and stats fields below are checked against rettui's
code. The WireGuard and HAProxy parts are standard configurations, and the
whole setup has not been tested on live nodes.

## What you are building

```
                    public clients (Sideband, rettui, other transport nodes)
                                      |
                               rns.example.org:4242  (no IFAC)
                                      |
                         HAProxy on a small public box
                      plain TCP, leastconn, health checks
                     /                |                 \
              front :4242        back :4242         side :4242     public entry on every node
                  |  \              |  \                 |
                  |   +-- dials -->  |   +-- dials -->    |        private backbone, IFAC
                  +------------ dials ------------------->+        (listener :4243 on back, side)
                  |                  |                    |
            upstream A         upstream B           upstream C     public networks you connect out to
```

Three ideas keep it standing when something breaks:

1. **The public entry never depends on anything else.** Each node listens on
   its own public `:4242`. A load balancer in front drops a dead node after a
   few failed checks. If the WireGuard links or an upstream fail, visitors still
   connect.
2. **The private backbone is a separate, locked network.** Nodes link to each
   other over a private path with IFAC (a network name and passphrase), so
   nothing outside your own nodes can join or inject traffic.
3. **Every upstream sits on two nodes.** One dead upstream, or one dead node,
   then costs you reach, never the whole network.

## What you need

- Three or more hosts (a VPS or home server each), with Docker or systemd.
- A small public host for the load balancer (it can be one of the three).
- WireGuard installed on every node (`wireguard-tools`; the kernel module is built in on current Linux).
- A DNS name for the public entry, and one per node if you want to test them
  individually.
- A rettui with `rettui node`, the stats page and, if you want them, the
  *Name interfaces on the stats page* setting and remote management. See
  [Settings Reference](Settings-Reference).

## 1. Set up each node

Each node is a headless rettui, set up the same way. With Docker Compose:

```yaml
services:
  rettui:
    image: ghcr.io/rettui-dev/rettui:latest
    restart: unless-stopped
    command: ["node", "--entry-point", "4242", "--reachable-on", "front.rns.example.org"]
    environment:
      STATS_LISTEN: "0.0.0.0:8741"
      STATS_TOKEN_FILE: /run/secrets/stats_token      # optional, see step 6
    ports:
      - "4242:4242"                    # public entry
      - "127.0.0.1:8741:8741"          # stats, for your reverse proxy only
    volumes:
      - ./data:/data
```

See [Docker](Docker) for the volume and user settings of the image. A node
announces itself (its identity and name are public); the first run says so.

**Always give `--entry-point 4242`** (or `RETTUI_NODE_ENTRY_POINT`) on a node
that also has a private listener. Without it, `rettui node` takes the first
enabled TCP server in the config as the entry point, and gives that one
`mode = gateway` and the `--reachable-on` address. With the port named, it uses
the server on that port, so the backbone listener is left as you wrote it. See
[Hosting a Node](Hosting-a-Node#a-public-node-with-no-ui).

On the node that should **only dial** (front in the diagram) you can skip any
private listener. On nodes that **receive** private links (back and side),
publish the backbone port on the WireGuard address only, never on a public
address:

```yaml
    ports:
      - "4242:4242"
      - "10.77.0.2:4243:4243"          # backbone listener, WireGuard address only
```

(With `network_mode: host` there is no `ports:` section; see step 3.)

## 2. Write the Reticulum config

rettui keeps the config in `<data dir>/reticulum/config`. The Reticulum tab of
the web or terminal UI edits it too. Restart Reticulum after any change.

Pick one network name and one passphrase for the whole backbone, and generate
the passphrase once:

```
openssl rand -base64 32
```

### A node that receives backbone links (back, side)

```ini
[reticulum]
  enable_transport = Yes

[interfaces]
  [[Public entry point]]
    type = TCPServerInterface
    enabled = Yes
    listen_ip = 0.0.0.0
    listen_port = 4242
    mode = gateway
    # no IFAC here: public clients could not connect

  [[Backbone]]
    type = TCPServerInterface
    enabled = Yes
    listen_ip = 10.77.0.2        # this node's WireGuard address (0.0.0.0 inside a bridged container)
    listen_port = 4243
    network_name = my-backbone
    passphrase = <the generated passphrase>
```


### A node that dials (add to each dialling node)

```ini
  [[Backbone to side]]
    type = TCPClientInterface
    enabled = Yes
    target_host = 10.77.0.3
    target_port = 4243
    network_name = my-backbone
    passphrase = <the generated passphrase>
```

One dial per pair is enough: front dials back and side, back dials side. A
dialled link reconnects by itself.

### Links out to public networks (upstreams)

Put each public network you connect to on **two** nodes, not all three. In the
example, A is on front and back, B on back and side, C on front and side:

```ini
  [[Upstream A]]
    type = TCPClientInterface
    enabled = Yes
    target_host = <their host>
    target_port = <their port>
    announce_cap = 2
    ingress_control = Yes
    # no IFAC: they are public networks
    # leave max_reconnect_tries unset
```

- `announce_cap = 2` is the default share of the interface's bitrate for
  announces. Setting it explicitly keeps it from changing under you. Go lower on
  an upstream that floods you when it reconnects.
- `ingress_control = Yes` holds back bursts of announces from new or flapping
  sources. Keep it on for every upstream.
- **Never set `max_reconnect_tries`.** Unset, a dead upstream is retried
  forever. With a number set, the interface gives up once it runs out and
  only a restart brings it back.
- Keep each node's own address out of its own upstream list, so it never
  dials itself.
- `mode = gateway` goes on your public entry points. Leave the mode of an
  upstream alone unless its operators say otherwise.

## 3. Link the nodes privately with WireGuard

WireGuard gives every node a private address and carries the backbone between
them. Reticulum's TCP links are plain long-lived TCP streams, so they run over
it unchanged, each node sees its peers' real private addresses, and the only
port exposed to the internet is WireGuard's own.

Use a private range that does not clash with anything you have, for example
`10.77.0.0/24`: front `10.77.0.1`, back `10.77.0.2`, side `10.77.0.3`.

### Keys

On each node:

```
umask 077
wg genkey | tee /etc/wireguard/private.key | wg pubkey > /etc/wireguard/public.key
```

Keep `private.key` on the node. Share only the public keys. For extra
protection, a pre-shared key per pair can be added (`wg genpsk`).

### `/etc/wireguard/wg0.conf` on front

```ini
[Interface]
Address = 10.77.0.1/24
ListenPort = 51820
PrivateKey = <front private key>

[Peer]
# back
PublicKey = <back public key>
AllowedIPs = 10.77.0.2/32
Endpoint = back.example.org:51820
PersistentKeepalive = 25

[Peer]
# side
PublicKey = <side public key>
AllowedIPs = 10.77.0.3/32
Endpoint = side.example.org:51820
PersistentKeepalive = 25
```

Write `wg0.conf` on back and side the same way, each with its own
`Address`, its own private key, and the other two as peers. Use
`AllowedIPs = <peer address>/32` only, so the tunnel carries nothing but
node-to-node traffic. `PersistentKeepalive = 25` is needed on any peer behind
NAT, and does no harm elsewhere.

Bring it up and keep it up across reboots:

```
sudo chmod 600 /etc/wireguard/wg0.conf
sudo systemctl enable --now wg-quick@wg0
sudo wg show
```

`wg show` should list each peer with a recent handshake. Check
`ping 10.77.0.2` from front.

### Firewall

- Allow UDP `51820` between the nodes only (each node allows it from the other
  nodes' public addresses).
- Allow `4243/tcp` on `wg0` only. Do not open it on the public interface.
- Allow `4242/tcp` from the load balancer (or from everywhere, if you skip
  it).

### Point Reticulum at the WireGuard addresses

Listeners (back and side) bind to their own WireGuard address:

```ini
  [[Backbone]]
    type = TCPServerInterface
    enabled = Yes
    listen_ip = 10.77.0.2        # this node's WireGuard address
    listen_port = 4243
    network_name = my-backbone
    passphrase = <the generated passphrase>
```

Dialling nodes use the listener's WireGuard address:

```ini
  [[Backbone to back]]
    type = TCPClientInterface
    enabled = Yes
    target_host = 10.77.0.2
    target_port = 4243
    network_name = my-backbone
    passphrase = <the generated passphrase>
```

IFAC stays on even though WireGuard already encrypts the link: it makes a node
drop anything that is not from your own backbone, even if a peer is added to
the tunnel by mistake.

### With Docker

WireGuard runs on the host, so the container has to reach the host's `wg0`
address:

- Simplest: run the rettui container with `network_mode: host`, so it sees
  `wg0` and can bind `10.77.0.2` directly. Then drop the `ports:` lines for
  `4242` and `4243` (a host-network container listens on the host's own
  addresses) and give the public listener `listen_ip = 0.0.0.0`.
- Or keep bridge networking and publish the backbone port on the WireGuard
  address only: `"10.77.0.2:4243:4243"`, with the listener inside the
  container on `listen_ip = 0.0.0.0`. Dialling still uses `10.77.0.x` from the
  container, which routes out through the host.

Start WireGuard before the containers. Docker cannot publish a port on an
address the host doesn't have yet, so a container that publishes
`10.77.0.2:4243` fails to start until `wg0` is up. Make Docker wait for it
(`systemctl edit docker`, then `After=wg-quick@wg0.service` and
`Requires=wg-quick@wg0.service`), or use `network_mode: host`. For a rettui run
by systemd, put `After=wg-quick@wg0.service` and `Wants=wg-quick@wg0.service`
in its unit. A dialled interface retries until the tunnel is up.

## 4. Put one address in front of the nodes

Use a TCP load balancer on a small public host. HAProxy:

```
global
    maxconn 4096

defaults
    mode tcp
    option clitcpka
    option srvtcpka
    timeout connect 5s
    timeout client  1d
    timeout server  1d
    timeout tunnel  1d

frontend rns_in
    bind :4242
    default_backend rns_nodes

backend rns_nodes
    balance leastconn
    default-server inter 10s fall 3 rise 2
    server front <front-public-ip>:4242 check
    server back  <back-public-ip>:4242  check
    server side  <side-public-ip>:4242  check
```

- A health check every 10 seconds, and a node is dropped after 3 failures.
- **Do not enable `send-proxy`.** Reticulum does not understand the PROXY
  protocol and would read it as garbage.
- Do not let the proxy time out idle connections: Reticulum links are long
  lived, hence the one-day timeouts.
- Check the file before you start it:
  `docker run --rm -v "$PWD/haproxy.cfg:/usr/local/etc/haproxy/haproxy.cfg:ro" haproxy:3.0-alpine haproxy -c -f /usr/local/etc/haproxy/haproxy.cfg`
- On each node allow `4242/tcp` from the load balancer only, if you can.
- Every proxied client arrives from the load balancer's address. If you would
  rather keep real addresses, skip the proxy and use DNS round-robin across
  the three public addresses. You lose the health checks.
- Point your public name (`rns.example.org`) at the load balancer. Give each
  node its own name too (`front.rns.example.org`, ...) pointing at its public
  address, so you can test them one at a time.

## 5. Check it works

Work from the outside in.

1. **WireGuard:** `sudo wg show` lists every peer with a recent handshake,
   and `nc -vz 10.77.0.2 4243` from each dialling node connects.
2. **Listener bound correctly:** `ss -ltn | grep 4243` on the listening nodes
   shows the WireGuard address you meant, never a public one.
3. **Reticulum links up:** in rettui, Tools, **Check interfaces** shows each
   backbone interface up. The Status tab shows traffic on it.
4. **IFAC works:** change the passphrase on one dialling interface for a
   moment. The TCP link opens, the other end drops the traffic, and the log
   shows an IFAC problem. Change it back.
5. **Traffic crosses:** announce from a client attached to front and look for
   a path from a client attached to side. A path with a hop count through the
   backbone means the nodes are forwarding.
6. **Failure tests**, one at a time:
   - Stop Reticulum on one node. The public name keeps answering within a
     minute (the load balancer drops it), and the others still reach each
     other.
   - Block one upstream (a firewall rule is enough). Its interface goes
     offline, and the network stays up through the other node that has it.
7. **Public entry:** connect a client to the public name. Then
   `ss -tn state established '( sport = :4242 )'` on a node shows the client.

## 6. Watch it

Each node can serve a read-only stats page with no login, so publish it only
behind a reverse proxy on a private or restricted address.

- `STATS_LISTEN` (or `--stats-listen`) serves `/stats.json`: totals only, so
  how many interfaces are online of how many, traffic, announce queue
  figures, peers heard. See [Hosting a Node](Hosting-a-Node).
- To see **which** upstream is down, turn on *Name interfaces on the stats
  page* (`stats_interfaces` in `settings.json`, or in the terminal UI; the web
  UI can turn it off but not on) on each node. `interfaces.list` then gives, for each interface, its name, whether it
  is online, and its bytes in and out. Addresses, hosts and ports are never in
  it, but the names are public, so set `stats_interface_names` (*Interfaces on
  the stats page*) to the upstreams you want shown, such as `Upstream A,
  Upstream B`, separated by commas, and leave your own listeners out. Left
  empty it lists every interface. It lists at most 32, and says
  `list_truncated` when it left some out.
- A status website can read these: see "Host a status page" below.
- A token (`STATS_TOKEN_FILE`) lets the website also read the peer list; it
  is optional.
- Alert on an upstream being offline for longer than about ten minutes, not on
  the first drop. Upstreams flap.
- Good extra signals: `interfaces.online` falling, and the announce queue
  staying full (`announce_queue.full` stuck at `true`).

## 7. Manage it remotely (optional)

`MANAGE_LISTEN` with `MANAGE_SECRET_FILE` lets a website you run change a few
settings, a few keys of the Reticulum config, and restart Reticulum, with
signed requests. It can change, on an interface that already exists, its
`enabled`, `mode`, `announce_cap`, `bitrate` and `ingress_control`, with a
confirm-or-roll-back window. Turning an interface or Transport **on** from
afar is refused unless the node runs with `MANAGE_ALLOW_ENABLE=yes`. It cannot
add interfaces; that is a file edit plus a restart.

- Put it on the WireGuard address (the website's host can be a peer of the
  tunnel) and set `MANAGE_ALLOW` to the website's address.
- The secret file must be readable by the container's user only.

See [Hosting a Node](Hosting-a-Node#remote-management) and
[Docker](Docker) for the variables.

## Host a status page

The [rettui website](https://github.com/rettui-dev/website) can run as a status
page for your backbone: for each node, whether it is up, its uptime over 90
days, its stats, a map of which node dials which, and each upstream as up or
down. It can also alert you when a node goes down. It is a separate small
server (Node.js 24.7 or later, or Docker), and it is not part of rettui. This
section is the short path for this backbone. Its own wiki has the full
reference: [Configuration](https://github.com/rettui-dev/website/wiki/Configuration),
[Node Stats](https://github.com/rettui-dev/website/wiki/Node-Stats),
[Connecting Nodes](https://github.com/rettui-dev/website/wiki/Connecting-Nodes) and
[WireGuard for Nodes](https://github.com/rettui-dev/website/wiki/WireGuard-for-Nodes).

Run it on a host of its own, or on one of your nodes' hosts, and not behind
the same load balancer name as your entry point.

### 1. Let the website reach each node's stats

The stats page has no login, so it travels over WireGuard, not the internet.
Make the website host a fourth WireGuard peer. In the example it is
`10.77.0.10`: add it as a `[Peer]` with `AllowedIPs = 10.77.0.10/32` to each
node's `wg0.conf`, and give it a `wg0.conf` with the three nodes as peers
(`AllowedIPs = 10.77.0.1/32`, `10.77.0.2/32`, `10.77.0.3/32`). Allow
`8741/tcp` on `wg0` only, as for `4243`.

Then publish each node's stats on its WireGuard address instead of loopback.
In the node's compose file replace the `127.0.0.1:8741:8741` line with
`"10.77.0.2:8741:8741"` (that node's own address), with `STATS_LISTEN:
"0.0.0.0:8741"` as before. Without Docker, give `--stats-listen
10.77.0.2:8741`. From the website host, `curl
http://10.77.0.2:8741/stats.json` should answer.

Make a stats token for each node if you want exact peer counts (optional):
`openssl rand -hex 32 > secrets/front.token`, `chmod 600`, and the same file
as `STATS_TOKEN_FILE` on the node. See [Hosting a Node](Hosting-a-Node#the-peer-list-for-whoever-has-the-token).

### 2. Turn on named interfaces on each node

On every node set *Name interfaces on the stats page* (`stats_interfaces`) and,
to keep your own listeners out, *Interfaces on the stats page*
(`stats_interface_names`) to the upstream names, as in step 6. The website
decides whether an upstream is up from this list, never by probing it.

### 3. Write the website's config

Save this as `config.yaml` next to the website's `compose.yaml`. The nodes
are the ones in this guide, and the names in `upstreams` must be the
interface section names in each node's Reticulum config (`[[Upstream A]]`),
in any case.

```yaml
site_mode: status
site:
  name: Example backbone
  url: https://status.example.org
  description: Public entry points of the example backbone.

nodes:
  # The load balancer: monitored as the public address, with the nodes behind it grouped under it.
  - address: rns.example.org:4242
    name: Front door
    proxy_for:
      - front.rns.example.org:4242
      - back.rns.example.org:4242
      - side.rns.example.org:4242

  - address: front.rns.example.org:4242
    name: Front
    stats_url: http://10.77.0.1:8741/stats.json
    # stats_token_file: secrets/front.token
    upstreams:
      - name: Upstream A
      - name: Upstream C
    links:
      - to: Back
      - to: Side
  - address: back.rns.example.org:4242
    name: Back
    stats_url: http://10.77.0.2:8741/stats.json
    upstreams:
      - name: Upstream A
      - name: Upstream B
    links:
      - to: Side
  - address: side.rns.example.org:4242
    name: Side
    stats_url: http://10.77.0.3:8741/stats.json
    upstreams:
      - name: Upstream B
      - name: Upstream C
```

- A node is checked by opening a TCP connection to its `address` every 30
  seconds, so each node needs a public name that reaches its own `:4242`
  (the per-node names from step 4).
- `stats_url` may be plain `http` only to a private or loopback address, such
  as these WireGuard ones. Over anything else use `https`.
- An upstream is drawn as a grey box with a line to its node, and is marked up
  or down from the node's own stats. A box is down only when every node that has it reports it
  offline, so two-node placement shows a one-node outage as up. An upstream is
  public: give `address:` only if you want it shown.
- `links` are declared here. Add `manage_url` and `manage_secret_file` to a
  node, and `detect_links: true` at the top, to have the website read them from
  the node's Reticulum config instead, which also needs the remote
  management of step 7 and at least one user; see
  [Connecting Nodes](https://github.com/rettui-dev/website/wiki/Connecting-Nodes).
- Users, logins and alerts are optional. Without users nothing is locked and
  everything above is public. Look at what the page shows before you publish it;
  [Public Data and Stats API](https://github.com/rettui-dev/website/wiki/Public-Data-and-Stats-API)
  lists it.

### 4. Run it

```yaml
services:
  website:
    image: rettui-website
    build: https://github.com/rettui-dev/website.git
    restart: unless-stopped
    ports:
      - "127.0.0.1:8080:8080"
    environment:
      DATA_DIR: /data
      CONFIG_FILE: /config/config.yaml
    volumes:
      - status-data:/data
      - ./config.yaml:/config/config.yaml:ro
      - ./secrets:/config/secrets:ro
    read_only: true
    tmpfs:
      - /tmp
    cap_drop:
      - ALL
    security_opt:
      - no-new-privileges:true

volumes:
  status-data:
```

This is the website's own `compose.yaml` with the config mounted. `docker
compose up -d --build`, then `curl http://127.0.0.1:8080/healthz` answers `ok`
and `/api/status` lists the nodes. History is kept in the `status-data` volume;
keep that on a local volume, not NFS.

Put the website behind a reverse proxy that does TLS, on `status.example.org`
(Caddy or nginx; nothing in rettui's setup depends on which). The login cookie
is `Secure`, so the site must be served over https once it has users. The host
must also reach the WireGuard network: install WireGuard on it, as on the
nodes, and start it before the container.

### 5. Check it

1. The Front door and each node show **up**, with a connect time. If one is
   down, the website cannot open its `:4242`.
2. Each node's card shows stats (version, interfaces online, announce queue). If it doesn't,
   `curl` the `stats_url` from the website host, and check the WireGuard handshake
   and the `8741/tcp` rule.
3. The network map shows the three nodes, the arrows for `links`, and each
   upstream box as **Up** or **Down**. A box that stays "External" has no
   match: the name differs from the interface section name, or
   `stats_interfaces` is off on that node.
4. Stop one upstream (a firewall rule is enough) and wait a few checks: its box
   goes down on that node's line, and stays up on the other.
5. If you set up alerts, stop a node's Reticulum and wait for the message. A
   node counts as down after two failed checks in a row.

The status page alerts on a node being down, and not on an upstream being down;
for that, watch `interfaces.list` yourself, as in "Watch it".

## Safe changes

- Change one node at a time. Check the Status tab shows the interface online
  and the online count back to what it was before you move on.
- Restarting Reticulum takes a node some time to rejoin, so wait for the
  online count to recover before the next node.
- Rotate the backbone passphrase on all nodes in one maintenance window: a
  mismatch silently drops traffic and only the log says why.

## What this does not protect against

- Routes learned through a dead upstream can stay in the path table until
  they expire, because paths via an interface are dropped when it is removed,
  not when it is merely offline. Two-node placement hides most of
  this: a fresh announce over the other path replaces the route.
- The load balancer and the DNS name are single points. Give the name a short
  TTL, and be ready to point it at one node directly.
- If all nodes share one hosting provider, one provider outage takes them
  all.

## Troubleshooting

- **Connection refused.** The listener is not on the address you dial, or on
  the wrong side of Docker's network. Check `ss -ltn`.
- **Connects, then nothing.** IFAC mismatch (network name or passphrase). The
  log says so.
- **No route or timeout.** WireGuard is down (no recent handshake in
  `wg show`; check the endpoint, the keys and UDP `51820`), or a firewall
  blocks `4243` on `wg0`.
- **Works directly, shows no clients through the proxy.** The proxy is not
  reaching the node. On the node, `ss -tn state established '( sport = :4242 )'`
  while a client connects shows whether a connection arrives at all.
- **Connection drops after a few seconds.** An idle or handshake timeout in
  the proxy.
- **An upstream shows as offline but the host is fine.** Check the log: it
  gives the reason (`Connection refused`, no answer, host name not found).
  rettui retries it by itself.

## Security notes

- Keep the backbone listener on the WireGuard address only, and keep IFAC on it.
- Never put IFAC on the public entry point or on the upstream links.
- Private keys and passphrases: files readable by their user only, never in a
  repository, never in the compose file as plain text if a secret store is
  available.
- The stats page has no login. Publish it only to your own reverse proxy.
- Interface names on the stats page are public: choose them on purpose.
