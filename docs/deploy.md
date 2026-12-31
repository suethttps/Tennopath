# Deploy

Production runs in containers on a VPS. The repository is public, so the **address,
port, domain, user and key never go to git**: they live in GitHub secrets.

```mermaid
flowchart LR
    U[Browser] -- HTTPS --> N[server nginx]
    N -- 127.0.0.1 --> W[web<br/>nginx + front]
    subgraph "Docker internal network (no ports on the server)"
        W -- /api --> B[back]
        B --> D[data-warframe]
        B --> P[(Postgres 18)]
        D --> P
    end
```

## Pipeline (`.github/workflows/deploy.yml`)

On each push to `master`, or by hand from the *Actions* tab:

1. it runs `mise run check` and `mise run tests`;
2. in parallel, it builds the `tennopath-back`, `tennopath-data` and `tennopath-web`
   images and pushes them to GHCR, tagged with the commit hash;
3. if everything passed, it copies the compose file and `deploy.sh` to the user's
   `tennopath` folder on the server and starts the images;
4. it checks `/api/health` through the public domain.

If the new version does not respond, `deploy.sh` goes back to the previous one by itself
and the pipeline fails.

## Secrets

They live in the repository's **`producao`** environment (*Settings → Environments*),
which only the `master` branch can use. PRs, including the ones from forks, have no
access to them.

| Secret | What it is |
|---|---|
| `DEPLOY_HOST` | server IP |
| `DEPLOY_USER` | SSH user (must be able to use Docker) |
| `DEPLOY_SSH_KEY` | private key used only by this deploy |
| `DEPLOY_KNOWN_HOSTS` | server public key, as `servidor ssh-ed25519 AAAA...` (`servidor` is the host alias the workflow uses) |
| `DEPLOY_PORT` | port of the web container on the server's `127.0.0.1` |
| `DEPLOY_DOMAIN` | public domain, without `https://` |
| `SMTP_PASSWORD` | password of the SMTP account that sends the sign-in link (see [Email](#email-accounts)) |

The database password and `DATA_WF_ADMIN_TOKEN` are generated on the first deploy and
live only in the server's `.env`. Losing that `.env` means losing access to the database.
The deploy also writes `PUBLIC_URL=https://<DEPLOY_DOMAIN>` there.

### Email (accounts)

The sign-in link goes out over SMTP. Its settings live in the `producao` environment, and
on every deploy the workflow writes them to the server's `.env.smtp` (mode 600), sent
over stdin so the password never shows up on a command line. The back reads that file
(`env_file`).

| Kind | Name | Value |
|---|---|---|
| Variable | `SMTP_HOST` | `painelsmtp.customshop.com.br` |
| Variable | `SMTP_PORT` | `587` |
| Variable | `SMTP_TLS` | `starttls` (or port `465` with `tls`) |
| Variable | `SMTP_USER` | `tbc76arvsm@tennopath.customshop.com.br` |
| Variable | `MAIL_FROM` | `Tennos Path <noreply@tennopath.customshop.com.br>` |
| Variable | `AUTH_EMAIL` | `on` to offer the email link; empty or `off`, only the authenticator app |
| Secret | `SMTP_PASSWORD` | the SMTP account's password |
| Secret | `REPORT_EMAIL` | where the daily usage report goes at midnight (Brasília); empty, no report |
| Secret | `VAPID_PRIVATE_KEY` | signs the rotation notifications (generate with `cargo run -- vapid-key` in `api/back`); empty, alerts only by email. Changing it cancels every existing subscription |

See [environment-variables.md](environment-variables.md). Changing them takes effect
on the next deploy. Until they are set, the site works but asking for the link answers
`502`.

Gmail rejects mail from a domain without SPF or DKIM (`550 5.7.26`). Production has
`AUTH_EMAIL=on`; turn it off if the sending domain loses both of them in DNS. The check is on the sender's own
domain, `tennopath.customshop.com.br`, not the parent one: an SPF `TXT` there with the
SMTP server's IP, ideally the DKIM key the SMTP panel generates too, plus a DMARC record.

When editing these records, keep the `A` record of `tennopath` (the server's IP, DNS
only). Without it the site goes down and the deploy fails at "Conferir o site público"
with `Could not resolve host`, even though the server itself was updated.

## Usage report

The back emails the usage report (site opens and active accounts, only numbers) to the
`REPORT_EMAIL` secret every midnight in Brasília. To get it at any other time:

- **Terminal:** `mise run report` (today so far), `mise run report ontem` or
  `mise run report 2026-12-20`. It runs the pipeline below through `gh`, so it needs
  `gh auth login` and permission to run workflows in the repository.
- **Pipeline** (`.github/workflows/report.yml`, *Relatório de uso*): only runs when
  started, from *Actions → Relatório de uso → Run workflow*. It checks the day, opens
  SSH to the server with the deploy secrets and runs `servico report <dia>` inside the
  `tennopath-back` container, which uses the site's database and SMTP. The address
  never goes through the pipeline, and the log only says which day was sent.
- **On the server:** `docker exec tennopath-back servico report [hoje|ontem|AAAA-MM-DD]
  [--to email]`.

A report sent by hand does not count as the midnight one. GitHub only offers *Run
workflow* once the file is on `master`.

## Setting up a server (once)

1. Generate a key just for the deploy and add the public one to the server's
   `authorized_keys`, with the `restrict` option.
2. Fill in the secrets above.
3. Install [`deploy/nginx-host.conf`](../deploy/nginx-host.conf) in the server's nginx,
   replacing its three placeholders: `__DOMINIO__` (domain), `__PORTA__` (port) and
   `__CERTIFICADO__` (certificate name). Run `nginx -t` before the reload.

## On the server

```bash
cd tennopath
docker compose -p tennopath -f docker-compose.prod.yml ps            # status
docker compose -p tennopath -f docker-compose.prod.yml logs -f back  # logs
./deploy.sh --rollback                                  # goes back to the previous version
docker exec tennopath-db pg_dump -U tennopath tennopath | gzip > backup.sql.gz
```

- On the first deploy the site opens before the catalog is ready: data-warframe takes
  about a minute to download the data.
- **Migrations are not undone by a rollback.** The old version starts with the database
  already migrated, so a migration must not delete or rename anything the previous
  version still uses.
