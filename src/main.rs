mod api;
mod assets;
mod config;
mod error;
mod html;
mod jmap;
mod routes;
mod sanitize;
mod session;
mod templates;
mod views;

#[tokio::main]
async fn main() -> std::process::ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();
    let config = match config::Config::from_env() {
        Ok(config) => config,
        Err(message) => {
            eprintln!("meskd-webmail: {message}");
            return std::process::ExitCode::FAILURE;
        }
    };
    if config.jmap_url.is_empty() {
        eprintln!("meskd-webmail: MESKD_WEBMAIL_JMAP_URL must be set");
        return std::process::ExitCode::FAILURE;
    }
    let bind = config.bind;
    let app = routes::build(config);
    let listener = match tokio::net::TcpListener::bind(bind).await {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("meskd-webmail: cannot bind {bind}: {error}");
            return std::process::ExitCode::FAILURE;
        }
    };
    tracing::info!("meskd-webmail listening on {bind}");
    match axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await
    {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("meskd-webmail: server error: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}
