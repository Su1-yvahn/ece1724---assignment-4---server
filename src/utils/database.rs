use super::query::Query;
use byteorder::{BigEndian, ReadBytesExt, WriteBytesExt};
use std::fs::OpenOptions;
use std::io::{BufRead, Write};

const PERSISTENT_SONG_DB: &str = ".songs.db";
const PERSISTENT_PLAY_LOG: &str = ".play.log";
const DEFAULT_SONG_VEC_SIZE: usize = 100000;

#[derive(Debug, serde::Deserialize)]
pub struct NewSong {
    pub title: String,
    pub artist: String,
    pub genre: String,
}

struct Song {
    m_id: usize,
    m_title: String,
    m_artist: String,
    m_genre: String,
    m_play_count: usize,
    m_static_format_length: usize,
    m_formatted_info: String,
}

struct SongLibrary {
    m_songs: Vec<Song>,
    m_persistent_song_db: std::fs::File,
    m_persistent_play_log: std::fs::File,
}

pub struct Database {
    m_songs: std::sync::RwLock<SongLibrary>,
    m_cache: std::sync::RwLock<std::collections::HashMap<Query, String>>,
}

impl NewSong {
    fn format(&self) -> String {
        std::format!(
            "\"title\":\"{}\",\"artist\":\"{}\",\"genre\":\"{}\"",
            self.title,
            self.artist,
            self.genre
        )
    }
}

impl Song {
    fn new(
        id: usize,
        title: String,
        artist: String,
        genre: String,
        input_static_format: String,
    ) -> Self {
        let mut static_format = "{".to_string();
        static_format += format!("\"id\":{},{},\"play_count\":", id, input_static_format).as_str();
        let static_format_length = static_format.len();
        static_format += (format!("{}", 0) + "}").as_str();
        Self {
            m_id: id,
            m_title: title,
            m_artist: artist,
            m_genre: genre,
            m_play_count: 0,
            m_static_format_length: static_format_length,
            m_formatted_info: static_format,
        }
    }

    fn play(&mut self) {
        self.m_play_count += 1;
        self.m_formatted_info.truncate(self.m_static_format_length);
        self.m_formatted_info += (format!("{}", self.m_play_count) + "}").as_str();
    }

    fn get_formatted_info(&self) -> String {
        self.m_formatted_info.clone()
    }

    fn match_query(&self, query: &Query) -> bool {
        query
            .title
            .as_ref()
            .map_or(true, |title| self.m_title.contains(title.as_str()))
            && query
                .artist
                .as_ref()
                .map_or(true, |artist| self.m_artist.contains(artist.as_str()))
            && query
                .genre
                .as_ref()
                .map_or(true, |genre| self.m_genre.contains(genre.as_str()))
    }
}

impl SongLibrary {
    fn new() -> std::io::Result<Self> {
        let songs = load_songs_from_persistent_storage()?;
        let persistent_songs = std::fs::OpenOptions::new()
            .read(true)
            .append(true)
            .create(true)
            .open(PERSISTENT_SONG_DB)?;
        let persistent_play_log = std::fs::OpenOptions::new()
            .read(true)
            .append(true)
            .create(true)
            .open(PERSISTENT_PLAY_LOG)?;
        Ok(Self {
            m_songs: songs,
            m_persistent_song_db: persistent_songs,
            m_persistent_play_log: persistent_play_log,
        })
    }

    fn add_song(
        &mut self,
        title: String,
        artist: String,
        genre: String,
        static_format: String,
    ) -> String {
        if let Err(e) = writeln!(self.m_persistent_song_db, "{{{}}}", static_format) {
            return format!("Failed to write into persistent storage: {}", e);
        }
        if let Err(e) = self.m_persistent_song_db.flush() {
            return format!("Failed to flush persistent storage: {}", e);
        }

        let id = self.m_songs.len() + 1;
        let song = Song::new(id, title, artist, genre, static_format);
        self.m_songs.push(song);
        self.m_songs.last().unwrap().get_formatted_info()
    }

    fn play(&mut self, id: usize) -> String {
        let idx = id - 1;

        if let Err(e) = self
            .m_persistent_play_log
            .write_u32::<BigEndian>(idx as u32)
        {
            return format!(
                "Failed to update play count of the song into the log: {}",
                e
            );
        }
        if let Err(e) = self.m_persistent_play_log.flush() {
            return format!("Failed to flush persistent play log: {}", e);
        }

        self.m_songs[idx].play();
        self.m_songs[idx].get_formatted_info()
    }

    fn search(&self, query: &Query) -> String {
        let matches: Vec<String> = self
            .m_songs
            .iter()
            .filter(|song| song.match_query(query))
            .map(|song| song.get_formatted_info())
            .collect();

        format!("[{}]", matches.join(","))
    }

    fn is_valid_id(&self, id: usize) -> bool {
        0 < id && id <= self.m_songs.len()
    }
}

impl Database {
    pub fn new() -> std::io::Result<Self> {
        Ok(Self {
            m_songs: std::sync::RwLock::new(SongLibrary::new()?),
            m_cache: std::sync::RwLock::new(std::collections::HashMap::new()),
        })
    }

    fn cache_lookup(&self, query: &Query) -> Option<String> {
        match self.m_cache.read().unwrap().get(query) {
            Some(result) => Some(result.clone()),
            None => None,
        }
    }

    fn add_to_cache(&self, query: Query, result: &String) {
        let mut writeable_cache = self.m_cache.write().unwrap();
        if writeable_cache.contains_key(&query) {
            return;
        }
        writeable_cache.insert(query, result.to_string());
    }

    fn clear_cache(&self) {
        self.m_cache.write().unwrap().clear();
    }

    fn add_song(
        &self,
        title: String,
        artist: String,
        genre: String,
        static_format: String,
    ) -> String {
        // Lock ordering: db(write) -> cache(write)
        let mut writeable_db = self.m_songs.write().unwrap();
        self.clear_cache();
        writeable_db.add_song(title, artist, genre, static_format)
    }

    pub fn search(&self, query: Query) -> String {
        match self.cache_lookup(&query) {
            Some(result) => return result,
            _ => {}
        }

        let readable_songs = self.m_songs.read().unwrap();
        let search_result = readable_songs.search(&query);
        self.add_to_cache(query, &search_result);
        search_result
    }

    pub fn insert(&self, new_song: NewSong) -> String {
        let title = new_song.title.to_string().to_lowercase();
        let artist = new_song.artist.to_string().to_lowercase();
        let genre = new_song.genre.to_string().to_lowercase();
        let static_format = new_song.format();

        self.add_song(title, artist, genre, static_format)
    }

    pub fn play(&self, id: usize) -> String {
        // Locking order: db(write) -> cache(write)
        let mut writeable_db = self.m_songs.write().unwrap();
        if false == writeable_db.is_valid_id(id) {
            return "{\"error\":\"Song not found\"}".to_string();
        }
        self.clear_cache();
        writeable_db.play(id)
    }
}

fn load_songs_from_persistent_storage() -> std::io::Result<Vec<Song>> {
    let mut songs: Vec<Song> = Vec::with_capacity(DEFAULT_SONG_VEC_SIZE);

    let song_db = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .open(PERSISTENT_SONG_DB)?;
    let song_db_reader = std::io::BufReader::new(&song_db);
    let mut consistent_pos: usize = 0;
    for (idx, line_result) in song_db_reader.lines().enumerate() {
        if line_result.is_err() {
            break;
        }
        let line = line_result.unwrap();
        let new_song_result = serde_json::from_str::<NewSong>(&line);
        if new_song_result.is_err() {
            break;
        }
        let new_song = new_song_result.unwrap();
        let title = new_song.title.to_string().to_lowercase();
        let artist = new_song.artist.to_string().to_lowercase();
        let genre = new_song.genre.to_string().to_lowercase();
        songs.push(Song::new(idx + 1, title, artist, genre, new_song.format()));
        consistent_pos += line.len() + 1;
    }
    song_db.set_len(consistent_pos as u64)?;

    let mut play_log = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .open(PERSISTENT_PLAY_LOG)?;
    consistent_pos = 0;
    while let read_result = play_log.read_u32::<BigEndian>() {
        if read_result.is_err() {
            break;
        }
        let idx = read_result.unwrap() as usize;
        if songs.len() <= idx {
            break;
        }
        songs[idx].play();
        consistent_pos += std::mem::size_of::<u32>();
    }
    play_log.set_len(consistent_pos as u64)?;

    Ok(songs)
}