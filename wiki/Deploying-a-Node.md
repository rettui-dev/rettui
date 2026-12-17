This page is for running a public rettui node on a server: a Reticulum
transport node that others connect to, and an LXMF propagation node that keeps
messages for people who are offline. It takes you from choosing `rettui node`
to a service that starts on boot. For what every flag does and for the stats
and management ports, see [Hosting a Node](Hosting-a-Node#a-public-node-with-no-ui).

## rettui, or `rettui node`

|  | `rettui` (client) | `rettui node` |
|--|-------------------|---------------|
| What it is | Your messenger: the terminal UI, the web UI (`--web`) or a command-line tool. | A headless relay for others. No terminal UI, no web UI, no login, reads no input. |
| What it runs | Your identity, your conversations and contacts, and a Reticulum instance that connects out. | A Reticulum instance with Transport on and a TCP server others connect to, plus a propagation node. |
| Whose data | Yours: messages, contacts, keys. | The node's own identity and settings. No one's conversations. |
| Choose it when | You want to send and read messages. | You have a server and want to give the network an entry point and message storage. |

Give a node a data directory of its own (`--data-dir`). The data directory
holds the identity, `settings.json`, the stores and the Reticulum config, so a
separate one means the node has its own identity and address, announced
publicly, and none of your messages or keys sit on the server. The node also
keeps its own Reticulum config in `reticulum/` inside it, so setting up the node
changes no other Reticulum program's config. Only one rettui can use a data
directory at a time: a second one says so and stops.

A client can host too. The terminal UI and the web UI can turn on a
propagation node, a NomadNet node and more from the settings (see
[Hosting a Node](Hosting-a-Node)). Choose `rettui node` when the machine is a
server and nobody sits at it: it has no UI, so everything is set with flags,
variables, `settings.json` and the Reticulum config file.

## Set up as a transport server

A node needs two things in its Reticulum config: Transport on, and an
interface that others can connect to. `rettui node` adds both the first time
it runs, and you edit the rest by hand.

### What `rettui node` writes

On the first run it saves, and prints each change with the file it is in:

- In the Reticulum config, `[reticulum]` gets `enable_transport = Yes`, and a
  `TCPServerInterface` named `Public entry point` is added, listening on
  `0.0.0.0` port 4242 with `mode = gateway`. If the config already has a TCP
  server (or a Backbone interface that listens), that one is used, and gets
  `mode = gateway` only if it has no mode.
- In `settings.json`, `pn_enabled` is turned on (the propagation node), and
  `rns_config` is set to the node's own Reticulum config.

It only adds what is missing and never changes a value you set. You can edit
both files afterwards, and later runs need no flags. The Reticulum config is
`reticulum/config` in the data directory (`/var/lib/rettui-node/reticulum/config`
in the examples below). Before changing it, rettui keeps a copy as
`config.backup` beside it.

### What you set by hand

Stop the node, edit the config, and start it again. These are the keys you will
most often want, using Reticulum's own names:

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
    discoverable = Yes
    reachable_on = rns.example.org

  [[Another transport]]
    type = TCPClientInterface
    enabled = Yes
    target_host = transport.example.net
    target_port = 4242
```

- **Port and address:** `listen_port` is 4242 unless you change it
  (`--entry-point PORT` sets it when the node adds the server). `listen_ip`
  is `0.0.0.0`, every address. Set one address (`--listen-ip`, or edit it) to
  listen on that one only. A `BackboneInterface` is the other kind of server
  rettui accepts: it uses `listen_on` and `port` instead.
- **Gateway mode:** `mode = gateway` makes the node answer path requests for
  the clients connected to it, as a public entry point should.
- **Discoverable:** `discoverable = Yes` announces the interface so others can
  find it by interface discovery. `reachable_on` is the host name or IP
  address they should connect to. `--reachable-on HOST` sets both when the
  node adds the server.
- **IFAC:** to make a private node that only those who know a secret can
  connect to, set `network_name` and `passphrase` on the interface. Clients
  need the same on their side. Skip them for a public node. The config file
  then holds a secret: rettui makes it readable by its owner only.
- **Joining the wider network:** a server with only a listener is an island.
  Add a `TCPClientInterface` for one or more other transport nodes
  (`target_host` and `target_port`, as above), so your clients can reach
  destinations beyond you. Pick nodes you trust to be up. With *Discover
  interfaces* on, rettui also connects to entry points that others announce
  (see [Settings and Reticulum Config](Settings-and-Reticulum-Config)).
- **No server at all:** `--no-entry-point` adds no TCP server. Transport still
  goes on, and others connect over the interfaces already in the config.

The Reticulum tab in the terminal UI or the web UI edits the same file, with
an **Entry point** button (`E` in the terminal UI) for the steps above. On a
headless server, edit the file with a text editor while the node is stopped.

### Firewall

Open only the entry point's port, TCP, in the server's firewall and in any
cloud security group in front of it: 4242 unless you chose another. Do not
open the stats port or the manage port (see Security below).

### How clients connect

On the client, add a `TCPClientInterface` with your host name or address as
`target_host` and the port as `target_port` (the Reticulum tab can do this, or
the getting-started guide). If you set IFAC on the node, give the client the
same `network_name` and `passphrase`. A node that is `discoverable` is also
found by clients with *Discover interfaces* on.

## Settings to adjust

Most nodes need few. Set them in `settings.json` with the node stopped (the
data directory's file, for example `/var/lib/rettui-node/settings.json`), or in
the terminal UI against the same data directory, again with the node stopped.
Each field is in [Settings Reference](Settings-Reference).

- `pn_name`: the name the propagation node announces (also `--name`).
- `pn_storage_mb` and `pn_transfer_kb`: the most it stores, and the largest
  message it takes. Size them for the disk. The defaults are 500 MB and 256 KB.
- `pn_stamp_cost`: the work a sender must do for each message.
- `pn_autopeer`, `pn_autopeer_depth`, `pn_max_peers` and `pn_static_peers`:
  which other propagation nodes yours passes messages to. Auto-peer is off
  until you turn it on.
- `announce_interval_mins`: how often the node announces.
- `log_level`: how much `rettui.log` holds.
- `update_check`: whether rettui checks for a new release once a day.
- `stats_interfaces` and `stats_interface_names`: whether the stats page
  lists interfaces by name, and which. Off by default.
- Services you do not want served: the node serves whatever the settings turn
  on, such as a NomadNet node (`node_executable_pages` runs page scripts), an
  RRC hub (`hub_enabled`) or rncp receiving (`rncp_listen`). The node names
  each one at start. Turn off any you did not mean to run.

## Docker Compose

Save this as `compose.yaml` in an empty folder. It uses the release image and
keeps everything in `./data` next to it. The variables are the ones
[Docker](Docker) lists.

```yaml
services:
  rettui-node:
    image: ghcr.io/rettui-dev/rettui:latest
    container_name: rettui-node
    restart: unless-stopped
    command: ["node"]
    environment:
      # Files in ./data belong to this user and group (see `id -u` and `id -g`).
      PUID: "1000"
      PGID: "1000"
      # Where others reach this node, and the name it announces.
      RETTUI_NODE_REACHABLE_ON: "rns.example.org"
      RETTUI_NODE_NAME: "Hilltop"
      # Optional: a read-only JSON summary at /stats.json, for a status page.
      # STATS_LISTEN: "0.0.0.0:8741"
    volumes:
      - ./data:/data
    ports:
      - "4242:4242"
      # The stats page, for a reverse proxy on this machine only.
      # - "127.0.0.1:8741:8741"
```

```sh
docker compose up -d
docker compose logs rettui-node   # its addresses, and what it set up
```

The first start writes the Reticulum config to `./data/reticulum/config` and
the settings to `./data/settings.json`, as above. The variables are kept, so
you can delete them from the file later. Anything you edit by hand in
`./data/reticulum/config` needs `docker compose restart rettui-node` to take
effect. A `command:` with flags works too: `command: ["node", "--reachable-on",
"rns.example.org"]` (a flag wins over its variable).

## systemd

For a server without Docker. Install the binary as `/usr/local/bin/rettui`
(see [Installing](Installing)), then make a user and an environment file.

```sh
sudo useradd --system --home-dir /var/lib/rettui-node --shell /usr/sbin/nologin rettui-node
sudo install -d /etc/rettui
sudo tee /etc/rettui/node.env >/dev/null <<'EOF'
RETTUI_NODE_REACHABLE_ON=rns.example.org
RETTUI_NODE_NAME=Hilltop
EOF
```

Save this as `/etc/systemd/system/rettui-node.service`:

```ini
[Unit]
Description=rettui public node
Wants=network-online.target
After=network-online.target

[Service]
User=rettui-node
Group=rettui-node
EnvironmentFile=/etc/rettui/node.env
ExecStart=/usr/local/bin/rettui --data-dir /var/lib/rettui-node node
StateDirectory=rettui-node
Restart=on-failure
RestartSec=10
NoNewPrivileges=true
ProtectSystem=strict
ProtectHome=true
PrivateTmp=true

[Install]
WantedBy=multi-user.target
```

```sh
sudo systemctl daemon-reload
sudo systemctl enable --now rettui-node
sudo journalctl -u rettui-node -e
```

`StateDirectory=rettui-node` makes `/var/lib/rettui-node` and gives it to the
service's user, and `ProtectSystem=strict` leaves only that writable, which is
where the node keeps its config and messages. The service needs no
`--rns-config`: the node makes its own Reticulum config in `reticulum/` in the
data directory. `systemctl stop` saves everything and leaves the network
cleanly. For the stats page, add `--stats-listen 127.0.0.1:8741` to
`ExecStart`: it has no variable outside Docker, and it is not saved, so give it
on every start.

## More than one node

For one public address backed by several nodes, a private IFAC mesh over WireGuard, and
careful links out to other networks, see [Running a Public Backbone](Running-a-Public-Backbone).

## Checking that it works

- **The log:** `journalctl -u rettui-node -e`, or `docker compose logs
  rettui-node`. At start it prints the node's LXMF address, the propagation
  node's address, where it listens, and how many interfaces are online. It
  repeats that every 10 minutes. `rettui.log` in the data directory has the
  rest.
- **From a client:** add a `TCPClientInterface` to your node, and check the
  Status tab shows it online. The Network tab has a check for entry points
  (see [Network](Network)).
- **Stats:** with `--stats-listen`, `curl http://127.0.0.1:8741/stats.json`
  gives the interfaces online, clients connected, peers heard and what the
  propagation node stores. See
  [Hosting a Node](Hosting-a-Node#a-stats-page-for-a-status-page).

## Upgrading

The data directory stays as it is.

- **Binary:** `rettui update` replaces a release binary (`--yes` skips the
  question), or put the new binary in place by hand. Then
  `sudo systemctl restart rettui-node`. See [Installing](Installing#updating).
- **Docker:** `docker compose pull`, then `docker compose up -d`.

Read the changelog before a major version: a newer data directory may not be
readable by an older rettui.

## Backups

`rettui backup` copies the node's identity and settings, and can seal them
with a passphrase. It does not include the propagation node's stored messages,
which rettui makes again. See [Data and Storage](Data-and-Storage#backups) and
[Sealed Backups](Sealed-Backups). Also keep a copy of
`reticulum/config` if you edited it by hand.

    sudo -u rettui-node rettui --data-dir /var/lib/rettui-node backup /tmp/node-backup.tar.gz

Move the file off the server after. The identity is the node's address. Whoever has the backup can pose as the
node.

## Security

- **Never publish the stats port or the manage port to the internet.** The
  stats listener has no login and no TLS. Bind it to `127.0.0.1` and put a
  reverse proxy in front if a website needs it. The manage port (`--manage-listen`)
  lets a signed website change settings: reach it only from that website, with
  `--manage-allow`, and keep its secret file readable by the service's user
  only. See [Hosting a Node](Hosting-a-Node#remote-management).
- **Open one port:** the entry point's. Nothing else on the node needs to be
  reachable from outside.
- **The node announces itself.** Its identity, address and name are public.
- **Treat the data directory as private:** it holds the identity key and, if
  you set one, the IFAC passphrase.
