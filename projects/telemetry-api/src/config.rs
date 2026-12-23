pub struct Config {
    pub database_url: String,
    pub port: u16,
}

impl Config {
    pub fn from_env() -> Self {
        let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
        let port = match std::env::var("PORT") {
            Ok(p) => p.parse().expect("PORT must be a number"),
            Err(_) => 3000,
        };

        Self { database_url, port }
    }
}
