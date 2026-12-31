-- Avisos de rotação: o jogador escolhe de quais vendedores quer saber quando o estoque
-- renova, por notificação no aparelho (Web Push, sem conta) e/ou por e-mail (conta com e-mail).

-- O último estoque visto de cada vendedor (`mark`: o que muda quando ele renova).
CREATE TABLE vendor_seen (
    vendor  text        PRIMARY KEY,
    mark    text        NOT NULL,
    seen_at timestamptz NOT NULL DEFAULT now()
);

-- Cada renovação vira uma novidade. Quem foi avisado guarda até qual (`last_news`).
CREATE TABLE vendor_news (
    id         bigint      GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    vendor     text        NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX vendor_news_created_idx ON vendor_news (created_at);

-- Um navegador inscrito. O endereço é do serviço de push do navegador (Google, Mozilla,
-- Apple, Microsoft); as chaves cifram a mensagem para só o navegador ler.
CREATE TABLE push_alerts (
    endpoint   text        PRIMARY KEY,
    p256dh     text        NOT NULL,
    auth       text        NOT NULL,
    vendors    text[]      NOT NULL CHECK (cardinality(vendors) > 0),
    locale     text        NOT NULL,
    last_news  bigint      NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);

-- Avisos por e-mail, para o e-mail da conta. `unsubscribe` vai no link do e-mail e só
-- serve para desligar estes avisos.
CREATE TABLE email_alerts (
    account_id  bigint      PRIMARY KEY REFERENCES accounts ON DELETE CASCADE,
    vendors     text[]      NOT NULL CHECK (cardinality(vendors) > 0),
    locale      text        NOT NULL,
    last_news   bigint      NOT NULL,
    unsubscribe text        NOT NULL UNIQUE,
    created_at  timestamptz NOT NULL DEFAULT now()
);
