#[derive(Hash, serde::Deserialize, Debug, Eq, PartialEq)]
pub struct Query {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub genre: Option<String>,
}

impl Query {
    pub fn get_processed_query(&self) -> Query {
        fn lower(opt: &Option<String>) -> Option<String> {
            opt.as_ref().map(|s| s.to_lowercase())
        }

        Query {
            title: lower(&self.title),
            artist: lower(&self.artist),
            genre: lower(&self.genre),
        }
    }
}