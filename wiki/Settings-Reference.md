Every setting in `settings.json`, with its type, its default and what it
accepts. For how the settings editor works (the groups, the checks, the
Reticulum config editor), see
[Settings and Reticulum Config](Settings-and-Reticulum-Config).

## The file

`settings.json` is in the data directory, `~/.local/share/rettui/` unless
you gave `--data-dir` (for Docker, `./data/settings.json`). With several
identities, each has its own, in its folder in `identities/` (see
[Data and Storage](Data-and-Storage#several-identities)). It is a JSON object,
readable by its owner only.

- **Editing:** use the Status tab of either UI. To edit the file by hand,
  stop rettui first: rettui writes the whole file when it saves, so a change
  made while it runs is lost or written over.
- **Missing keys:** a setting that isn't in the file has its default. A new
  install starts with every setting written out.
- **Unknown keys:** a key rettui doesn't know is ignored when it reads the
  file, and left out the next time rettui saves it. Check spelling against the
  tables below.
- **Wrong values:** a value of the wrong kind (a word where a number goes)
  stops the file from being read as it is. The Android app moves it aside and
  starts with what could be read; elsewhere rettui stops and says which file.
  Values typed in the Status tab are checked before they are saved; a value
  written by hand is checked only for its kind, so keep to the ranges here.
  A file over 1 MB is refused.
- **When changes apply:** at once, except three settings that wait for the
  next start: `announce_at_start`, `disconnect_bootstrap_only` and
  `rns_config`.
- **Text settings** can't hold control characters, invisible characters or
  characters that change the text's direction.

In the tables, **Type** is `text`, `true/false`, a whole number (`number`) or
a choice of words. **Unset** means the setting is empty: `null` in the file,
or the key absent. The **Web UI** column says whether the web UI may change
the setting. *No* means terminal only: the setting decides what runs on this
computer or which files it reads, and the web login must not control that.
Change those in the terminal UI, or in the file with rettui stopped. *Off
only* means the web UI may turn the setting off but not on. See
[What the web UI can't change](Settings-and-Reticulum-Config).

## Settings that matter for `rettui node`

[`rettui node`](Hosting-a-Node#a-public-node-with-no-ui) runs a public node
with no UI, so nobody can open the Status tab on it. Set these in
`settings.json` before the first run, or check them after it. For the whole
job (install, service, firewall), see [Deploying a Node](Deploying-a-Node).

| Setting | Why check it |
|---------|--------------|
| [`pn_enabled`](#hosting) | The first run turns it on. Set it to `false` with rettui stopped to stop the propagation node; `--no-propagation` doesn't do that. |
| [`pn_storage_mb`](#hosting) | Disk the propagation node may fill with other people's messages. Size it for the disk (500 by default). |
| [`pn_transfer_kb`](#hosting) | Largest message anyone may send through it (256 by default). |
| [`pn_stamp_cost`](#hosting) | Proof of work each sender must do (23 by default, from LXMF 1.3.2's 22.5). Higher costs senders more, and keeps junk out. |
| [`pn_autopeer`](#hosting), [`pn_autopeer_depth`](#hosting), [`pn_max_peers`](#hosting), [`pn_static_peers`](#hosting) | Which other propagation nodes it passes messages to. Auto-peering is off by default, because it takes on other nodes' load and storage. |
| [`pn_name`](#hosting) | The name the propagation node announces. Without it, the display name is announced, which is public. |
| [`display_name`](#profile) | Public: announced with the node's LXMF address. |
| [`announce_schedule`](#profile) and the announce settings | How often the node's LXMF address is announced. |
| [`rns_config`](#system) | Which Reticulum config the node uses. The first run saves its own, in `reticulum/` in the data directory, if none is set. |
| [`node_enabled`](#hosting) | Serves pages as a NomadNet node to everyone who connects. |
| [`node_executable_pages`](#hosting), [`node_script_path`](#hosting), [`node_script_timeout_secs`](#hosting) | Whether page scripts run, with which `PATH`, and for how long. Leave scripts off unless you wrote them. |
| [`hub_enabled`](#hosting), [`hub_open_rooms`](#hosting) | An RRC hub, and whether anyone may make rooms on it. |
| [`git_host_enabled`](#hosting), [`git_host_access`](#hosting), [`git_host_push_mb`](#hosting), [`git_host_repo_mb`](#hosting) | rngit repositories served to everyone the access rules allow, and how big a push and a repository may be. |
| [`rncp_listen`](#hosting), [`rncp_allowed`](#hosting), [`rncp_dir`](#hosting) | Files received with rncp, and from whom. Nobody is let in unless listed. |
| [`stats_interfaces`](#hosting), [`stats_interface_names`](#hosting) | Whether the stats page names interfaces, and which. See [A stats page for a status page](Hosting-a-Node#a-stats-page-for-a-status-page). |
| [`log_level`](#system) | How much goes to `rettui.log`. `warn` is quiet; use `info` while setting up. `RETTUI_LOG` overrides it. |
| [`update_check`](#system) | Off by default. On, the node asks GitHub once a day for the newest release, and GitHub sees the node's IP address. |
| [`discovered_entry_points`](#system), [`disconnect_bootstrap_only`](#system) | Whether the node connects to entry points found by interface discovery. A public node usually leaves these off. |
| [`message_storage_mb`](#messages), [`downloads_quota_mb`](#messages) | Disk limits for the node's own messages and received files. |

A node serves every service that is on in these settings to everyone who
connects, and names each one when it starts. See
[What it serves](Hosting-a-Node#a-public-node-with-no-ui). Remote management
can change only a few settings, and never turns a service on: see
[Remote management](Hosting-a-Node#remote-management).

## Profile

Your name, icon and announces.

| Key | Type | Default | What it does | Web UI |
|-----|------|---------|--------------|--------|
| `display_name` | text | `rettui user` | Name sent in your LXMF announces, and your RRC nick unless a hub has its own. 1 to 128 characters. The default is a placeholder: at the first start it becomes `rettui` and the first 10 characters of your LXMF address, such as `rettui a0a1a2a3a4`. A name you choose stays. | Yes |
| `icon` | text | unset | Your icon, sent with your messages for Sideband, Columba and MeshChat to show: the name of a Material Design Icon, such as `account` or `radio-tower` (see [pictogrammers.com/library/mdi](https://pictogrammers.com/library/mdi)). Unset sends none. | Yes |
| `icon_color` | colour | `#0b0b10` | The icon's colour, as `#rrggbb`. | Yes |
| `icon_background` | colour | `#4fd6e0` | The colour behind the icon, as `#rrggbb`. | Yes |
| `announce_at_start` | true/false | `true` | Announce your LXMF address when rettui starts. Used from the next start. | Yes |
| `announce_schedule` | choice | `random` | When the address is announced on its own. `random`: at a random time between the two limits below, picked again each time. `fixed`: every `announce_interval_mins`. `off`: only at start and when you announce. | Yes |
| `announce_random_min_mins` | number | `60` | With `random`: the shortest time between announces, in minutes. 60 to 360. | Yes |
| `announce_random_max_mins` | number | `360` | With `random`: the longest time between announces, in minutes. 60 to 360. | Yes |
| `announce_interval_mins` | number | `360` | With `fixed`: minutes between announces. 60 to 360. | Yes |

## Messages

Delivery, what is accepted, what is sent, and how much is kept.

| Key | Type | Default | What it does | Web UI |
|-----|------|---------|--------------|--------|
| `propagation_node` | text | unset | Your outbound propagation node: its address, 32 hex characters. | Yes |
| `auto_propagation_node` | true/false | `false` | Pick the propagation node by itself: the nearest that answers fastest. The one picked sees who your propagated messages are for and when you collect yours. | Yes |
| `sync_interval_mins` | number | `120` | Minutes between propagation node syncs. 0 turns them off. At most 525600. | Yes |
| `resend_on_announce` | true/false | `true` | Send failed text messages again when their recipient announces. | Yes |
| `unknown_senders` | choice | `show` | What becomes of messages from people who aren't contacts. `show`: shown like any, marked as unknown. `requests`: kept aside as message requests, with no notifications. `ignore`: dropped. | Yes |
| `answer_commands` | choice | `off` | Answer Sideband's ping, echo and signal report commands: `off`, `trusted` (contacts you trust) or `contacts` (any contact). At most one answer a minute to each sender. | Yes |
| `stamp_cost` | number | `0` | Proof of work asked of senders who aren't contacts, announced with your address. 8 to 16 is usual. Messages without it are dropped. 0 asks none. At most 254. | Yes |
| `max_message_kb` | number | `1000` | Largest message taken, in kilobytes. Bigger ones are refused. 0 takes any size. At most 1000000. | Yes |
| `markdown_messages` | true/false | `true` | Mark the messages you write as Markdown, so clients that format it show them formatted. | Yes |
| `picture_size` | choice | `medium` | Pictures you send are made smaller first: `small` (480 pixels on the longest side), `medium` (1024), `large` (2048) or `original`. GIFs go as they are. | Yes |
| `voice_mode` | choice | `3200` | The Codec2 mode voice messages are sent in: `3200`, `2400`, `1600`, `1400`, `1300`, `1200` or `700C`, in bits a second. Lower modes are smaller and harder to make out. | Yes |
| `voice_recorder` | text | unset | The program the terminal UI records voice messages with. It must write raw 16-bit little-endian mono 8 kHz sound to its output. Unset uses the first of `parecord`, `arecord`, `rec` and `ffmpeg` found. | No |
| `print_command` | text | unset | The program the terminal UI prints a paper message's QR code with, given a PNG file: where `{}` is in the command, else at the end, as in `lp -d office`. Unset uses `lp`, else `lpr`. | No |
| `messages_kept` | number | `1000` | Newest messages each conversation keeps; older ones move to `archive/`. 0 keeps all. At most 1000000. | Yes |
| `message_storage_mb` | number | `0` | Most disk, in megabytes, the store and the archive may use together; the oldest archived months are deleted to stay within it. 0 is no limit. See [Message history](Data-and-Storage#message-history). | Yes |
| `downloads_quota_mb` | number | `2000` | Most disk, in megabytes, that received files may use. A file that would go over isn't saved (the message is kept). 0 is no limit. | Yes |
| `rrc_messages_kept` | number | `500` | Newest messages each RRC room and whisper conversation keeps. 50 to 100000. | Yes |

## Location

Sharing where you are, and following others on the map. See
[Messaging](Messaging#locations-and-the-map).

| Key | Type | Default | What it does | Web UI |
|-----|------|---------|--------------|--------|
| `location` | text | unset | Where this station is, as `latitude, longitude` in degrees (`51.5074, -0.1278`). Shared with `L` in the terminal UI, and sent to answer location requests if they're answered. | Yes |
| `location_requests` | choice | `off` | Answer Sideband's location (telemetry) requests with `location`: `off`, `trusted` or `contacts`. | Yes |
| `telemetry_sensors` | true/false | `false` | Send this computer's sensor readings (battery, processor, memory, storage) with its location. | Yes |
| `telemetry_every_mins` | number | `0` | Minutes between sending your location to every contact you trust. 0 doesn't. At most 525600. | Yes |
| `telemetry_collector` | text | unset | The LXMF address (32 hex characters) of a telemetry collector, which keeps everyone's newest locations. | Yes |
| `collector_send_mins` | number | `0` | Minutes between sending your location to the collector. 0 doesn't. At most 525600. | Yes |
| `collector_ask_mins` | number | `0` | Minutes between asking the collector for everyone's locations. 0 doesn't. At most 525600. | Yes |
| `collector_serve` | choice | `off` | Be a collector: answer collector requests with the newest location of everyone who has sent you one. `off`, `trusted` or `contacts`. | Yes |
| `telemetry_mqtt` | text | unset | An MQTT server to pass the places you hear on to: `mqtt://host`, `mqtt://host:1883` or `mqtt://user:password@host`. The password is kept in the file as written. | Yes |
| `map_tiles` | text | `https://tile.openstreetmap.org/{z}/{x}/{y}.png` | Where the web UI's map gets its tiles, with `{z}`, `{x}` and `{y}` in it. Must start with `http://` or `https://`. rettui fetches and keeps them. Unset draws the map without tiles. | Yes |
| `map_tiles_file` | text | unset | An MBTiles file the map takes its tiles from first. It must be a readable MBTiles file. | No |

## Browsing

The NomadNet browser and rngit.

| Key | Type | Default | What it does | Web UI |
|-----|------|---------|--------------|--------|
| `home` | text | unset | The page the browser's home key opens: a node address (32 hex characters), then optionally `:` and a path starting with `/`, such as `<hash>:/page/index.mu`. | Yes |
| `browser_new_tabs` | true/false | `true` | A saved page or node picked from the Browser's list opens in a tab of its own. | Yes |
| `partials_other_nodes` | true/false | `false` | Let a page's partials come from other nodes than the page's own. Off, they come from the page's node only. | Yes |
| `partial_min_refresh_secs` | number | `5` | The fewest seconds between a partial's reloads, whatever the page asks for. 1 to 86400. | Yes |
| `cache_hours` | number | `24` | Hours NomadNet pages and images stay cached. 0 turns the cache off. At most 8760. | Yes |
| `nomad_files_dir` | text | unset | The folder files saved from NomadNet pages go in. Unset uses `downloads/` in the data directory. It must exist, or its parent must. | No |
| `rngit_identity` | true/false | `false` | Ask rngit nodes as the identity stock rngit keeps (`~/.rngit/client_identity`, or `$RNGIT_CONFIG`) instead of your own. See [Repos](Repos#who-you-are-to-a-node). | No |
| `rngit_timeout_secs` | number | `120` | Seconds a request to an rngit node may take. 10 to 3600. Copying a repository or downloading a release file may take an hour, or this if longer. | Yes |

## Hosting

Services you run for others. Each is off until you turn it on. See
[Hosting a Node](Hosting-a-Node). Folder settings below take `~/` for your
home folder, and the folder's parent must exist.

### NomadNet node

| Key | Type | Default | What it does | Web UI |
|-----|------|---------|--------------|--------|
| `node_enabled` | true/false | `false` | Serve the pages in the node folder as a NomadNet node. | Yes |
| `node_name` | text | unset | The name the node announces. Unset uses the display name. | Yes |
| `node_announce_interval_mins` | number | `360` | Minutes between node announces. 0 announces only at start. At most 525600. | Yes |
| `node_dir` | text | unset | The folder with the node's `pages/` and `files/`. Unset uses `node/` in the data directory. | No |
| `node_executable_pages` | true/false | `false` | Run executable pages as programs (NomadNet dynamic pages). Turn on only with scripts you trust. | Off only |
| `node_script_path` | text | unset | The `PATH` page scripts run with: folders joined with colons, or `host` for rettui's own. Unset uses `/usr/bin:/bin`. At most 4096 characters. | No |
| `node_script_timeout_secs` | number | `10` | Seconds a page script may run before it is stopped. 1 to 120. A running script holds up the node's other requests. | Yes |

### Propagation node

| Key | Type | Default | What it does | Web UI |
|-----|------|---------|--------------|--------|
| `pn_enabled` | true/false | `false` | Keep messages for people who are offline until they collect them, and pass them on to other propagation nodes. See [Propagation node](Hosting-a-Node#propagation-node). | Yes |
| `pn_name` | text | unset | The name it announces. Unset uses the display name. At most 128 characters. | Yes |
| `pn_stamp_cost` | number | `23` | Proof of work asked of each message sent through it. 13 (LXMF's least) to 254. | Yes |
| `pn_storage_mb` | number | `500` | Most disk, in megabytes, its messages may use (`propagation/` in the data directory); the oldest go first. 1 or more. | Yes |
| `pn_transfer_kb` | number | `256` | Largest message a client may send through it, in kilobytes. 1 to 10240. | Yes |
| `pn_autopeer` | true/false | `false` | Pass its messages on to propagation nodes heard announcing within `pn_autopeer_depth` hops, as `lxmd` does. Off, it peers only with `pn_static_peers`. | Yes |
| `pn_autopeer_depth` | number | `4` | How many hops away a node may be to auto-peer with. 0 to 128. | Yes |
| `pn_max_peers` | number | `20` | Most propagation nodes it passes messages on to, static peers among them. 0 to 1000. | Yes |
| `pn_static_peers` | text | unset | Propagation nodes always peered with, however far: addresses (32 hex characters) separated by commas or spaces. | Yes |

### RRC hub

| Key | Type | Default | What it does | Web UI |
|-----|------|---------|--------------|--------|
| `hub_enabled` | true/false | `false` | Run an RRC chat hub (rsRRCD's) on your Reticulum, with an address of its own. See [RRC hub](Hosting-a-Node#rrc-hub). | Yes |
| `hub_name` | text | unset | The name the hub announces and welcomes people with. Unset uses the display name. At most 128 characters. | Yes |
| `hub_greeting` | text | unset | Sent to everyone who connects. `\n` starts a new line. At most 4096 bytes. | Yes |
| `hub_announce_interval_mins` | number | `360` | Minutes between hub announces. 0 announces only at start. At most 525600. | Yes |
| `hub_open_rooms` | true/false | `false` | Anyone may make a room by joining it. Off, only you can. | Yes |

### rngit repositories

| Key | Type | Default | What it does | Web UI |
|-----|------|---------|--------------|--------|
| `git_host_enabled` | true/false | `false` | Let others clone the repositories in the folder below over Reticulum (`git clone rns://...`). See [rngit repositories](Hosting-a-Node#rngit-repositories). | Yes |
| `git_host_name` | text | unset | The name the git node announces. Unset announces none, as stock rngit does. At most 128 characters. | Yes |
| `git_host_dir` | text | unset | The folder of repositories, as `group/name.git`. Unset uses `git-host/` in the data directory. | No |
| `git_host_access` | text | unset | Who may read every repository, as in a `.allowed` file: `r:all` for anyone, `r:<32 hex identity>` for one person, several separated by commas. Unset leaves it to each repository's `.allowed` file. At most 1000 characters. | Yes |
| `git_host_push_mb` | number | `256` | Largest push or clone the node takes or sends in one piece, in megabytes. It is held in memory. 1 to 2048. | Yes |
| `git_host_repo_mb` | number | `1024` | Most one repository may come to on disk, in megabytes. A push that would go over is refused. 1 or more. | Yes |
| `git_host_prune` | true/false | `false` | When a fork or mirror is synced, remove the branches and tags its source no longer has. | Yes |
| `git_host_pages` | true/false | `true` | Serve NomadNet pages to browse the hosted repositories. Each visitor sees only what they may clone. | Yes |

### rncp and the stats page

| Key | Type | Default | What it does | Web UI |
|-----|------|---------|--------------|--------|
| `rncp_listen` | true/false | `false` | Take files sent with `rncp` to your rncp address, from `rncp_allowed` only. | Off only |
| `rncp_allowed` | text | unset | Identity hashes (32 hex characters) that may send files, separated by commas or spaces. Nobody else is let in. | No |
| `rncp_dir` | text | unset | Where received files are saved. Unset uses `received/` in the data directory. | No |
| `stats_interfaces` | true/false | `false` | List each interface by name, with whether it is up and its bytes, on the stats page (`/stats.json`). Names are not public otherwise. See [A stats page for a status page](Hosting-a-Node#a-stats-page-for-a-status-page). | Off only |
| `stats_interface_names` | text | unset | Which interfaces that list has: their names in the Reticulum config, separated by commas. Unset lists all (32 at most). At most 1024 characters. | Yes |

## Display

| Key | Type | Default | What it does | Web UI |
|-----|------|---------|--------------|--------|
| `tui_theme` | choice | `dark` | The terminal UI's colours: `dark`, `light` or `basic` (16 colours). The web UI picks its own. | Yes |
| `clock` | choice | `24-hour` | Times as `24-hour` (14:05) or `12-hour` (2:05 PM), in both UIs. | Yes |
| `date_style` | choice | `month-day` | Dates as `month-day` (Oct 07), `day-month` (07 Oct) or `year-month-day` (2025-10-07). | Yes |
| `wrap_lines` | true/false | `false` | Wrap long lines in the text editors instead of scrolling sideways. | Yes |
| `show_joins` | true/false | `true` (`false` in the Android app) | Show people joining and leaving RRC rooms in the chat. | Yes |
| `chat_dates` | true/false | `true` | Show the date with the time of chat lines from earlier days. | Yes |

## Notifications

See [Notifications](Notifications).

| Key | Type | Default | What it does | Web UI |
|-----|------|---------|--------------|--------|
| `notify_messages` | true/false | `true` | Notify on new LXMF messages you aren't looking at. Each conversation can be muted. | Yes |
| `notify_rrc` | true/false | `true` | Notify from RRC hubs. Each hub and room has its own level. | Yes |
| `quiet_hours` | text | unset | No notifications between these times of day, by this computer's clock, as `22:00-07:00` (past midnight is fine). | Yes |
| `quiet_hours_trusted` | true/false | `true` | During quiet hours, messages from contacts you trust still notify. | Yes |

## System

| Key | Type | Default | What it does | Web UI |
|-----|------|---------|--------------|--------|
| `log_level` | choice | `warn` | How much goes to `rettui.log`: `error`, `warn`, `info`, `debug` or `trace`. The environment variable `RETTUI_LOG`, if set when rettui starts, decides instead. | Yes |
| `update_check` | true/false | `false` | Once a day, ask GitHub for the newest release and say if it is newer. One HTTPS request to `api.github.com`; nothing is downloaded. GitHub sees your IP address. | Yes |
| `update_prereleases` | true/false | `false` | Count prereleases as well as releases when checking for updates. | Yes |
| `discovered_entry_points` | number | `0` | How many entry points found by interface discovery rettui connects to, besides the interfaces in the Reticulum config. 0 to 16. Needs discovery on in the Reticulum config. | Yes |
| `disconnect_bootstrap_only` | true/false | `false` | With `discovered_entry_points` on: disconnect the interfaces marked Bootstrap only once that many found entry points are up. On, whoever announces entry points can take the place of the ones you chose. Used from the next start. | Off only |
| `keep_awake` | true/false | `false` | In the Android app: keep the phone's processor awake while rettui runs. Uses more battery. | Yes |
| `keep_running` | true/false | `true` | In the desktop app: closing the window leaves rettui running, with an icon in the system tray. | Yes |
| `minimize_to_tray` | true/false | `false` | In the desktop app: minimizing the window puts it in the system tray. | Yes |
| `rns_config` | text | unset | The Reticulum config directory, which must exist. Unset uses the standard location and joins a running shared instance such as `rnsd`. Used from the next start. | No |

## Kept by rettui

These are in `settings.json` but not in the settings editor. rettui sets
them; you don't need to.

| Key | Type | Default | What it does | Web UI |
|-----|------|---------|--------------|--------|
| `welcomed` | true/false | `true` (`false` in a new install) | The getting-started guide was seen. It shows at the first start. A file from before the guide counts as seen. | No editor |
| `identity_backed_up` | true/false | `false` | A copy of the identity was saved, so the first steps stop asking for one. | No editor |
| `show_first_steps` | true/false | `false` (`true` in a new install) | Show the first steps in the Status tab until they're taken or hidden. | No editor |
| `pane_widths` | object | `{}` (left out when empty) | How wide each tab's side list is in the terminal UI, in columns, by tab name (`{"messages": 40}`). Set by dragging, or with `<` and `>`. A tab not listed has its own default. | No editor |
