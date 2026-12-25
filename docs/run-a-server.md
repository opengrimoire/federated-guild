# Run a server

One server holds many separate groups, and servers never talk to each other. The operator sees who takes part, when, from which network address, and the definition of each study. The operator does not see the values of an organization. [privacy.md](privacy.md) has the complete list, so read it before you operate a server for others.

These steps use Debian 13. Other systems with systemd need only other commands to install Caddy.

## What you need

- A small computer with a public address. Two processors and 1 GB of memory are enough to start.
- A name that points to this computer, such as `guild.example.org`.
- Ports 80 and 443 open. Caddy uses port 80 to obtain the certificate.

## Install

1. Build the program on a computer with [Rust](https://rustup.rs) and a C compiler. The system of this computer must not be newer than the one of the server.

   ```sh
   cargo build --release --locked -p guild-server
   ```

2. Copy `target/release/guild-server` to `/usr/local/bin/guild-server` on the server. The other steps run on the server as root.

   ```sh
   chmod 755 /usr/local/bin/guild-server
   apt install caddy openssl
   ```

3. Create the user, the folder of the settings and the code. Only people with this code can create groups. Give it to them in private.

   ```sh
   useradd --system --shell /usr/sbin/nologin guild
   install --directory --owner root --group guild --mode 750 /etc/guild-server
   (umask 027 && openssl rand -hex 16 > /etc/guild-server/creation-code)
   chgrp guild /etc/guild-server/creation-code
   ```

4. Write `/etc/guild-server/config.toml`, with your name in `address`.

   ```toml
   listen = "127.0.0.1:8443"
   address = "https://guild.example.org"
   database = "/var/lib/guild-server/server.db"
   creation_code_file = "creation-code"
   behind_proxy = true
   ```

5. Write `/etc/systemd/system/guild-server.service`.

   ```ini
   [Unit]
   Description=Server of Federated Guild
   After=network-online.target
   Wants=network-online.target

   [Service]
   ExecStart=/usr/local/bin/guild-server /etc/guild-server/config.toml
   User=guild
   Group=guild
   StateDirectory=guild-server
   StateDirectoryMode=0700
   UMask=0077
   Restart=on-failure
   LimitNOFILE=4096
   NoNewPrivileges=yes
   CapabilityBoundingSet=
   PrivateDevices=yes
   PrivateTmp=yes
   ProtectHome=yes
   ProtectSystem=strict
   ProtectKernelModules=yes
   ProtectKernelTunables=yes
   ProtectControlGroups=yes
   RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX
   RestrictNamespaces=yes
   LockPersonality=yes
   MemoryDenyWriteExecute=yes
   SystemCallArchitectures=native

   [Install]
   WantedBy=multi-user.target
   ```

6. Write `/etc/caddy/Caddyfile`. Caddy obtains the certificate and renews it alone. Do not turn on its access log if you do not need it, because it would keep the addresses of the members.

   ```caddyfile
   guild.example.org {
       reverse_proxy 127.0.0.1:8443
   }
   ```

7. Start both programs.

   ```sh
   systemctl daemon-reload
   systemctl enable --now guild-server
   systemctl reload-or-restart caddy
   ```

8. Look at the result. The last line must be `204`.

   ```sh
   systemctl status guild-server
   curl --silent --output /dev/null --write-out '%{http_code}\n' https://guild.example.org/v1/health
   ```

A person can now create a group in the app, with the address `https://guild.example.org` and the code.

## Your own certificate

Without Caddy, the program can use the files of a certificate. In `config.toml`, remove `behind_proxy`, change `listen` and `address`, and add the part `[tls]` at the end. The user `guild` must be able to read both files. The program reads them again each hour, so a renewed certificate needs no restart.

```toml
listen = "0.0.0.0:8443"
address = "https://guild.example.org:8443"
database = "/var/lib/guild-server/server.db"
creation_code_file = "creation-code"

[tls]
certificate = "/etc/guild-server/certificate.pem"
key = "/etc/guild-server/key.pem"
```

Then run `systemctl restart guild-server`, and open the port 8443 in the firewall. A public server also needs protection against many connections, which a proxy gives.

## Limits

All limits have a default. Write only the ones that you want to change.

```toml
[limits]
groups = 100
connections = 1024
connections_per_address = 128
transit_megabytes = 64
```

The documentation of `Limits` in `crates/guild-server/src/config.rs` explains each one.

## Copy

The database is the only file that changes. Stop the program for the copy, so that the file is complete. The members wait and try again alone, so a stop of some minutes does no harm.

```sh
systemctl stop guild-server
install --mode 600 /var/lib/guild-server/server.db /root/guild-server-copy.db
systemctl start guild-server
```

Keep the copy in another computer, with `/etc/guild-server`. The copy has the names of the organizations and the definitions of the studies, so protect it as the server.

## Restore

```sh
systemctl stop guild-server
rm --force /var/lib/guild-server/server.db-wal /var/lib/guild-server/server.db-shm
install --owner guild --group guild --mode 600 /root/guild-server-copy.db /var/lib/guild-server/server.db
systemctl start guild-server
```

An old copy does not know what happened after it. The app of each administrator gives the server its newest list of organizations again, so the organizations that joined after the copy come back alone. Groups that are newer than the copy must be created again, and invitations without an answer must be sent again. Studies that were open must be proposed again. The results that the members already have stay on their computers.

## Update

1. Make a copy of the database, and one of the program.

   ```sh
   install --mode 755 /usr/local/bin/guild-server /root/guild-server-old
   ```

2. Build the new version and copy it to the server, for example to `/root/guild-server-new`. A plain copy over the old program fails while that program runs, so use `install`.

   ```sh
   install --mode 755 /root/guild-server-new /usr/local/bin/guild-server
   systemctl restart guild-server
   systemctl status guild-server
   ```

To go back, install `/root/guild-server-old` in the same way, and restore the copy of the database.

## Remove

Tell the members first. The app keeps their results, but no study can go on.

```sh
systemctl disable --now guild-server
rm --recursive /etc/guild-server /var/lib/guild-server
rm /etc/systemd/system/guild-server.service /usr/local/bin/guild-server
systemctl daemon-reload
userdel guild
```

Remove the name from `/etc/caddy/Caddyfile` too, and delete the copies.
