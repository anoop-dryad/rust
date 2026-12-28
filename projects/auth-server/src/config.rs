pub struct Config {
    pub signing_key_path: String,
    pub port: u16,
}

impl Config {
    pub fn from_env() -> Self {
        let signing_key_path =
            std::env::var("AUTH_SIGNING_KEY_PATH").expect("AUTH_SIGNING_KEY_PATH must be set");
        let port = match std::env::var("PORT") {
            Ok(p) => p.parse().expect("PORT must be a number"),
            Err(_) => 2000,
        };

        Self {
            signing_key_path,
            port,
        }
    }
}
