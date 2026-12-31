//! Uso do site e relatório diário por e-mail.
//!
//! Conta só números, sem guardar quem: quantas vezes o site foi aberto por dia (cada
//! abertura pergunta `/api/auth/me`, com ou sem conta) e quantas contas diferentes usaram
//! o site no dia (`accounts.last_active_on`). Uma pessoa que abre o site cinco vezes conta
//! cinco aberturas: é o fluxo de uso, não o número de pessoas.
//!
//! Com `REPORT_EMAIL`, o back manda à meia-noite de Brasília o resumo do dia que acabou.
//! Cada dia é mandado uma vez só (`daily_usage.reported_at`), mesmo se o servidor
//! reiniciar; ao subir, manda o de ontem se ainda não foi.

use std::{fmt::Write as _, sync::Arc, time::Duration};

use sqlx::PgPool;

use crate::mail::{Mail, Mailer};

/// Hoje no fuso de Brasília, em SQL (macro: o sqlx só aceita SQL fixo, montado com `concat!`).
macro_rules! today {
    () => {
        "(now() AT TIME ZONE 'America/Sao_Paulo')::date"
    };
}

/// Conta uma abertura do site hoje.
pub async fn count_open(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query(concat!(
        "INSERT INTO daily_usage (day, opens) VALUES (",
        today!(),
        ", 1) ON CONFLICT (day) DO UPDATE SET opens = daily_usage.opens + 1"
    ))
    .execute(pool)
    .await?;
    Ok(())
}

/// A conta usou o site: marca o dia e, se for o primeiro uso dela hoje, conta mais uma
/// conta ativa no dia.
pub async fn count_active(pool: &PgPool, account_id: i64) -> Result<(), sqlx::Error> {
    sqlx::query(concat!(
        "WITH today AS (SELECT ",
        today!(),
        " AS day), first AS (",
        " UPDATE accounts SET last_active_on = today.day FROM today",
        " WHERE id = $1 AND last_active_on IS DISTINCT FROM today.day RETURNING today.day",
        ") INSERT INTO daily_usage (day, active_accounts) SELECT day, 1 FROM first",
        " ON CONFLICT (day) DO UPDATE SET active_accounts = daily_usage.active_accounts + 1"
    ))
    .bind(account_id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Os números de um dia (`day`, `AAAA-MM-DD`) para o relatório.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stats {
    pub day: String,
    /// Dia ainda em andamento (relatório pedido na hora): até que horas, `HH:MM`.
    pub until: Option<String>,
    pub opens: i64,
    pub active: i64,
    /// Os últimos 7 dias até `day`, do mais antigo ao mais novo: (dia, aberturas, contas ativas).
    pub week: Vec<(String, i64, i64)>,
    pub active_7: i64,
    pub active_30: i64,
    pub accounts: i64,
    pub created: i64,
    pub email_only: i64,
    pub app_only: i64,
    pub both: i64,
}

pub async fn stats(pool: &PgPool, day: &str) -> Result<Stats, sqlx::Error> {
    let week: Vec<(String, i64, i64)> = sqlx::query_as(concat!(
        "SELECT d::date::text, coalesce(u.opens, 0), coalesce(u.active_accounts, 0)",
        " FROM generate_series($1::date - 6, $1::date, interval '1 day') AS d",
        " LEFT JOIN daily_usage u ON u.day = d::date ORDER BY d"
    ))
    .bind(day)
    .fetch_all(pool)
    .await?;
    let (opens, active) = week.last().map(|w| (w.1, w.2)).unwrap_or_default();
    let (active_7, active_30, accounts, created, email_only, app_only, both): (
        i64,
        i64,
        i64,
        i64,
        i64,
        i64,
        i64,
    ) = sqlx::query_as(concat!(
        "SELECT",
        " count(*) FILTER (WHERE last_active_on > $1::date - 7),",
        " count(*) FILTER (WHERE last_active_on > $1::date - 30),",
        " count(*),",
        " count(*) FILTER (WHERE (created_at AT TIME ZONE 'America/Sao_Paulo')::date = $1::date),",
        " count(*) FILTER (WHERE email IS NOT NULL AND totp_secret IS NULL),",
        " count(*) FILTER (WHERE email IS NULL AND totp_secret IS NOT NULL),",
        " count(*) FILTER (WHERE email IS NOT NULL AND totp_secret IS NOT NULL)",
        " FROM accounts"
    ))
    .bind(day)
    .fetch_one(pool)
    .await?;
    Ok(Stats {
        day: day.to_string(),
        until: None,
        opens,
        active,
        week,
        active_7,
        active_30,
        accounts,
        created,
        email_only,
        app_only,
        both,
    })
}

/// `AAAA-MM-DD` → `DD/MM/AAAA`.
fn br_date(day: &str) -> String {
    match day.split('-').collect::<Vec<_>>()[..] {
        [y, m, d] => format!("{d}/{m}/{y}"),
        _ => day.to_string(),
    }
}

pub fn mail(to: &str, s: &Stats) -> Mail {
    let day = match &s.until {
        Some(until) => format!("{} (até {until})", br_date(&s.day)),
        None => br_date(&s.day),
    };
    let week_opens: i64 = s.week.iter().map(|w| w.1).sum();
    let mut text = format!(
        "Tennos Path: uso em {day}\n\n\
         Aberturas do site: {}\n\
         Contas que usaram o site: {}\n\n\
         Contas ativas nos últimos 7 dias: {}\n\
         Contas ativas nos últimos 30 dias: {}\n\
         Contas no total: {} ({} novas no dia)\n\
         Entram só por e-mail: {} · só pelo app: {} · pelos dois: {}\n\n\
         Últimos 7 dias ({week_opens} aberturas):\n",
        s.opens,
        s.active,
        s.active_7,
        s.active_30,
        s.accounts,
        s.created,
        s.email_only,
        s.app_only,
        s.both
    );
    let mut rows = String::new();
    for (d, opens, active) in &s.week {
        let d = br_date(d);
        let _ = writeln!(text, "  {d}: {opens} aberturas, {active} contas");
        let _ = write!(
            rows,
            "<tr><td style=\"padding:4px 12px 4px 0\">{d}</td>\
             <td style=\"padding:4px 12px;text-align:right\">{opens}</td>\
             <td style=\"padding:4px 0 4px 12px;text-align:right\">{active}</td></tr>"
        );
    }
    text.push_str("\nSó contagens: o relatório não sabe quem abriu o site nem qual conta usou.\n");

    let line = |label: &str, value: String| {
        format!(
            "<tr><td style=\"padding:4px 16px 4px 0;color:#9aa4b2\">{label}</td>\
             <td style=\"padding:4px 0;font-weight:600\">{value}</td></tr>"
        )
    };
    let html = format!(
        "<!DOCTYPE html><html><body style=\"margin:0;background:#0f1115;color:#e6e9ef;\
         font-family:Inter,Segoe UI,Arial,sans-serif\">\
         <div style=\"max-width:520px;margin:0 auto;padding:24px\">\
         <h1 style=\"font-size:20px;margin:0 0 16px\">Tennos Path: uso em {day}</h1>\
         <table style=\"border-collapse:collapse;font-size:14px\">{}{}{}{}{}{}</table>\
         <h2 style=\"font-size:16px;margin:24px 0 8px\">Últimos 7 dias</h2>\
         <table style=\"border-collapse:collapse;font-size:14px\">\
         <tr style=\"color:#9aa4b2\"><td style=\"padding:4px 12px 4px 0\">Dia</td>\
         <td style=\"padding:4px 12px;text-align:right\">Aberturas</td>\
         <td style=\"padding:4px 0 4px 12px;text-align:right\">Contas</td></tr>{rows}</table>\
         <p style=\"font-size:12px;color:#9aa4b2;margin-top:24px\">Só contagens: o relatório \
         não sabe quem abriu o site nem qual conta usou.</p></div></body></html>",
        line("Aberturas do site", s.opens.to_string()),
        line("Contas que usaram o site", s.active.to_string()),
        line("Ativas nos últimos 7 dias", s.active_7.to_string()),
        line("Ativas nos últimos 30 dias", s.active_30.to_string()),
        line(
            "Contas no total",
            format!("{} ({} novas no dia)", s.accounts, s.created)
        ),
        line(
            "Só e-mail · só app · os dois",
            format!("{} · {} · {}", s.email_only, s.app_only, s.both)
        ),
    );
    Mail {
        to: to.to_string(),
        subject: format!("Tennos Path: uso em {day}"),
        text,
        html,
        unsubscribe: None,
    }
}

/// Manda o relatório de `day` se ainda não foi. Devolve se mandou agora.
pub async fn send_for(
    pool: &PgPool,
    mailer: &dyn Mailer,
    to: &str,
    day: &str,
) -> anyhow::Result<bool> {
    // marca antes de mandar: outra chamada ao mesmo tempo não manda de novo
    let claimed = sqlx::query(concat!(
        "INSERT INTO daily_usage (day, reported_at) VALUES ($1::date, now())",
        " ON CONFLICT (day) DO UPDATE SET reported_at = now()",
        " WHERE daily_usage.reported_at IS NULL"
    ))
    .bind(day)
    .execute(pool)
    .await?
    .rows_affected()
        == 1;
    if !claimed {
        return Ok(false);
    }
    let sent = async { mailer.send(mail(to, &stats(pool, day).await?)).await }.await;
    if let Err(e) = sent {
        // não foi: a próxima tentativa manda
        sqlx::query("UPDATE daily_usage SET reported_at = NULL WHERE day = $1::date")
            .bind(day)
            .execute(pool)
            .await?;
        return Err(e);
    }
    Ok(true)
}

/// Manda o relatório agora, fora do horário (`servico report`). `day`: `hoje` (até a hora
/// atual), `ontem` ou `AAAA-MM-DD`. Não conta como o envio da meia-noite. Devolve o dia.
pub async fn send_now(
    pool: &PgPool,
    mailer: &dyn Mailer,
    to: &str,
    day: &str,
) -> anyhow::Result<String> {
    let ok = day.len() == 10
        && day.bytes().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        });
    anyhow::ensure!(
        matches!(day, "hoje" | "ontem") || ok,
        "dia deve ser hoje, ontem ou AAAA-MM-DD (veio {day:?})"
    );
    let (day, until): (String, Option<String>) = sqlx::query_as(concat!(
        "SELECT d::text, CASE WHEN d = ",
        today!(),
        " THEN to_char(now() AT TIME ZONE 'America/Sao_Paulo', 'HH24:MI') END",
        " FROM (SELECT CASE $1 WHEN 'hoje' THEN ",
        today!(),
        " WHEN 'ontem' THEN ",
        today!(),
        " - 1 ELSE $1::date END AS d) AS x"
    ))
    .bind(day)
    .fetch_one(pool)
    .await?;
    let mut s = stats(pool, &day).await?;
    s.until = until;
    mailer.send(mail(to, &s)).await?;
    Ok(day)
}

/// Ontem no fuso de Brasília e quantos segundos faltam para a próxima meia-noite de lá.
async fn clock(pool: &PgPool) -> Result<(String, f64), sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT (",
        today!(),
        " - 1)::text, extract(epoch FROM",
        " ((date_trunc('day', now() AT TIME ZONE 'America/Sao_Paulo') + interval '1 day')",
        " AT TIME ZONE 'America/Sao_Paulo') - now())::float8"
    ))
    .fetch_one(pool)
    .await
}

/// Roda para sempre: manda o relatório do dia que acabou a cada meia-noite de Brasília.
pub async fn run(pool: PgPool, mailer: Arc<dyn Mailer>, to: String) {
    const RETRY: Duration = Duration::from_secs(15 * 60);
    loop {
        let wait = match clock(&pool).await {
            Ok((yesterday, until_midnight)) => {
                match send_for(&pool, mailer.as_ref(), &to, &yesterday).await {
                    Ok(true) => tracing::info!(day = %yesterday, "relatório diário mandado"),
                    Ok(false) => {}
                    Err(e) => {
                        tracing::warn!(day = %yesterday, "relatório diário não foi: {e:#}");
                        tokio::time::sleep(
                            RETRY.min(Duration::from_secs_f64(until_midnight.max(1.0))),
                        )
                        .await;
                        continue;
                    }
                }
                // um pouco depois da meia-noite, para o dia já ter virado
                Duration::from_secs_f64(until_midnight.max(0.0) + 5.0)
            }
            Err(e) => {
                tracing::warn!("relatório diário: banco fora do ar: {e}");
                RETRY
            }
        };
        tokio::time::sleep(wait).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_tem_os_numeros_e_nenhum_nome() {
        let mut s = Stats {
            day: "2026-12-28".into(),
            until: None,
            opens: 42,
            active: 5,
            week: vec![("2026-12-27".into(), 30, 4), ("2026-12-28".into(), 42, 5)],
            active_7: 9,
            active_30: 12,
            accounts: 20,
            created: 2,
            email_only: 11,
            app_only: 6,
            both: 3,
        };
        let m = mail("dono@exemplo.com", &s);
        assert_eq!(m.to, "dono@exemplo.com");
        assert_eq!(m.subject, "Tennos Path: uso em 28/12/2026");
        assert!(m.text.contains("Aberturas do site: 42"));
        assert!(m.text.contains("Contas que usaram o site: 5"));
        assert!(m.text.contains("Contas no total: 20 (2 novas no dia)"));
        assert!(m.text.contains("27/12/2026: 30 aberturas, 4 contas"));
        assert!(m.text.contains("Últimos 7 dias (72 aberturas)"));
        assert!(m.html.contains("11 · 6 · 3"));

        s.until = Some("14:30".into());
        assert_eq!(
            mail("dono@exemplo.com", &s).subject,
            "Tennos Path: uso em 28/12/2026 (até 14:30)"
        );
    }
}
