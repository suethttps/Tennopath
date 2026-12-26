-- Entrar com app autenticador (TOTP): nome de usuário + código de 6 dígitos, sem e-mail.
-- Uma conta tem e-mail, ou usuário com segredo, ou os dois.
ALTER TABLE accounts ALTER COLUMN email DROP NOT NULL;
ALTER TABLE accounts
    ADD COLUMN username       text   UNIQUE,  -- já em minúsculas
    ADD COLUMN totp_secret    bytea,          -- o app precisa do mesmo segredo para gerar o código
    ADD COLUMN totp_last_step bigint,         -- último intervalo de 30 s aceito: o código não vale duas vezes
    ADD CONSTRAINT accounts_has_login CHECK (
        email IS NOT NULL OR (username IS NOT NULL AND totp_secret IS NOT NULL)
    );

-- Tentativas para limitar: códigos errados (por usuário e por IP) e contas criadas (por IP).
CREATE TABLE auth_attempts (
    kind       text        NOT NULL CHECK (kind IN ('totp_failed', 'register')),
    username   text,
    ip         text,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX auth_attempts_username_idx ON auth_attempts (kind, username, created_at);
CREATE INDEX auth_attempts_ip_idx ON auth_attempts (kind, ip, created_at);
