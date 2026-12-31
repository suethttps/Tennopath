use std::{net::SocketAddr, sync::Arc};

use buildsframe_api::{
    alerts::{self, Push},
    catalog::Catalog,
    config::Config,
    db,
    mail::SmtpMailer,
    report,
    routes::{self, AppState},
};
use tower_http::trace::TraceLayer;
use tracing_subscriber::EnvFilter;

const USAGE: &str =
    "uso: servico [serve | report [hoje | ontem | AAAA-MM-DD] [--to e-mail] | vapid-key]
  serve      sobe a API (padrão)
  report     manda agora o relatório de uso do dia (padrão: hoje, até a hora atual) para
             --to ou, sem ele, para REPORT_EMAIL, e termina
  vapid-key  gera uma chave para VAPID_PRIVATE_KEY (notificações no aparelho) e termina";

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("vapid-key") {
        // não precisa de banco nem de configuração
        println!("{}", Push::new_key());
        return Ok(());
    }
    let config = Config::from_env()?;
    match args.first().map(String::as_str) {
        None | Some("serve") if args.len() <= 1 => serve(config).await,
        Some("report") => report_now(config, &args[1..]).await,
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
}

/// `servico report`: manda o relatório na hora, pelo mesmo SMTP, e termina.
async fn report_now(config: Config, args: &[String]) -> anyhow::Result<()> {
    let mut day = "hoje".to_string();
    let mut to = config.report_email.clone();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--to" => to = rest.next().cloned(),
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            other if !other.starts_with('-') => day = other.to_string(),
            _ => anyhow::bail!("opção desconhecida {arg:?}\n{USAGE}"),
        }
    }
    let to = to.ok_or_else(|| anyhow::anyhow!("sem destino: passe --to ou defina REPORT_EMAIL"))?;
    let pool = db::connect(&config.database_url).await?;
    let mailer = SmtpMailer::new(&config.smtp)?;
    let day = report::send_now(&pool, &mailer, &to, &day).await?;
    // não mostra o endereço: no GitHub Actions o log é público
    println!("relatório de {day} mandado");
    Ok(())
}

async fn serve(config: Config) -> anyhow::Result<()> {
    let state = AppState {
        pool: db::connect(&config.database_url).await?,
        catalog: Arc::new(Catalog::new(&config.data_warframe_url)),
        mailer: Arc::new(SmtpMailer::new(&config.smtp)?),
        public_url: config.public_url.clone().into(),
        auth_email: config.auth_email,
        push: config
            .vapid_private_key
            .as_deref()
            .map(|k| Push::new(k, &config.public_url).map(Arc::new))
            .transpose()?,
    };
    if let Some(to) = config.report_email.clone() {
        tracing::info!("relatório diário de uso ligado");
        tokio::spawn(report::run(state.pool.clone(), state.mailer.clone(), to));
    }
    if state.push.is_none() {
        tracing::info!("sem VAPID_PRIVATE_KEY: avisos de rotação só por e-mail");
    }
    tokio::spawn(alerts::run(state.clone()));
    // sem CORS: o site chama a API pela mesma origem (proxy do Vite em dev, nginx em produção),
    // e o cookie da sessão não deve valer para outros sites
    let app = routes::router(state).layer(TraceLayer::new_for_http());

    let addr = SocketAddr::from(([0, 0, 0, 0], config.port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(data_warframe = %config.data_warframe_url, "API ouvindo em http://{addr}");
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            tokio::signal::ctrl_c().await.ok();
        })
        .await?;
    Ok(())
}
