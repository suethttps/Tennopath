-- Uso do site por dia (fuso de Brasília), para o relatório diário. Só contagens: nada
-- de quem abriu o site nem de qual conta usou.
CREATE TABLE daily_usage (
    day             date PRIMARY KEY,
    -- quantas vezes o site foi aberto (cada abertura pergunta `/api/auth/me`)
    opens           bigint NOT NULL DEFAULT 0,
    -- quantas contas diferentes usaram o site no dia
    active_accounts bigint NOT NULL DEFAULT 0,
    -- quando o relatório do dia foi mandado (evita mandar duas vezes)
    reported_at     timestamptz
);

-- Último dia em que a conta usou o site: conta cada conta uma vez por dia e diz quantas
-- estão ativas nos últimos 7 e 30 dias.
ALTER TABLE accounts ADD COLUMN last_active_on date;
