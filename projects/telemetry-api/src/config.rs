pub struct Config {
    pub database_url: String,
    pub port: u16,
    pub auth_issuer: String,
    pub auth_jwks_url: String,
    pub auth_audience: String,
}

impl Config {
    pub fn from_env() -> Self {
        let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
        let port = match std::env::var("PORT") {
            Ok(p) => p.parse().expect("PORT must be a number"),
            Err(_) => 3000,
        };
        let auth_issuer = std::env::var("AUTH_ISSUER")
            .expect("AUTH_ISSUER must be set")
            .trim_end_matches('/')
            .to_string();
        let auth_jwks_url = std::env::var("AUTH_JWKS_URL").expect("AUTH_JWKS_URL url must be set");
        let auth_audience = std::env::var("AUTH_AUDIENCE").expect("AUTH_AUDIENCE must be set");

        Self {
            database_url,
            port,
            auth_issuer,
            auth_jwks_url,
            auth_audience,
        }
    }
}
