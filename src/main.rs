mod utils;

use utils::count::count;

use utils::database::{Database, NewSong};
use utils::query::Query;

use actix_web::{web, App, HttpResponse, HttpServer, Responder};

async fn song_search_handler(
    query: web::Query<Query>,
    db: web::Data<Database>,
) -> impl Responder {
    let processed = query.into_inner().get_processed_query();
    let json = db.search(processed);
    HttpResponse::Ok()
        .content_type("application/json")
        .body(json)

    
}

async fn song_add_handler(
    song: web::Json<NewSong>,
    db: web::Data<Database>,
) -> impl Responder {
    let json = db.insert(song.into_inner());
    HttpResponse::Ok()
        .content_type("application/json")
        .body(json)
}

async fn song_play_handler(
    path: web::Path<usize>, 
    db: web::Data<Database>
) -> impl Responder {
    let song_id = path.into_inner();
    let json = db.play(song_id);
    HttpResponse::Ok()
        .content_type("application/json")
        .body(json)
}

async fn hello() -> impl Responder {
    HttpResponse::Ok().body("Welcome to the Rust-powered web server!")
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    let song_db = web::Data::new(Database::new()?);

    let server = HttpServer::new(move || {
        App::new()
            .service(count)
            .service(web::resource("/").route(web::get().to(hello)))
            .service(
                web::resource("/songs/new")
                    .app_data(web::JsonConfig::default().limit(4096))
                    .app_data(song_db.clone())
                    .route(web::post().to(song_add_handler)),
            )
            .service(
                web::resource("/songs/search")
                    .app_data(song_db.clone())
                    .route(web::get().to(song_search_handler)),
            )
            .service(
                web::resource("/songs/play/{id}")
                    .app_data(song_db.clone())
                    .route(web::get().to(song_play_handler)),
            )
    })
    .bind(("127.0.0.1", 8080))?
    .run();

    println!("The server is currently listening on localhost:8080.");
    server.await
}