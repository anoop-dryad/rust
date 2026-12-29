pub struct Config {
    pub signing_key_path: String,
    pub port: u16,
    pub issuer: String,
    pub database_url: String,
}

impl Config {
    pub fn from_env() -> Self {
        let signing_key_path =
            std::env::var("AUTH_SIGNING_KEY_PATH").expect("AUTH_SIGNING_KEY_PATH must be set");
        let port = match std::env::var("PORT") {
            Ok(p) => p.parse().expect("PORT must be a number"),
            Err(_) => 2000,
        };
        let issuer = std::env::var("ISSUER").expect("ISSUER must be set");
        let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");

        Self {
            signing_key_path,
            port,
            issuer,
            database_url,
        }
    }
}
