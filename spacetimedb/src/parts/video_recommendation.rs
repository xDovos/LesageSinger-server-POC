use std::time::Duration;
use spacetimedb::{procedure, reducer, table, ProcedureContext, ReducerContext, ScheduleAt, SpacetimeType, Table};
use url::{Host, Url};
use crate::admin_user;
// ------------------- Types -------------------

#[derive(Debug, SpacetimeType, PartialEq, Eq, Clone)]
pub struct YtLinks{
    pub url: String,
}

impl YtLinks{
    pub fn validate_and_sanitize_url(&self)-> Result<String, String> {
        match Url::parse(&self.url){
            Ok(url) => {
                let host = url.host().unwrap_or(Host::Domain(""));
                if host == Host::Domain("youtube.com") {
                    if url.path() != "watch"{
                        return Err("Youtube url path is not 'watch'".to_string());
                    }
                    let mut query = url.query_pairs();
                    if let Some(part)= query.next(){
                        if part.0 == "v"{
                            return Ok(format!("https://youtube.com/watch?v={}", part.1));
                        }
                    }

                }else if host == Host::Domain("youtu.be")  {
                    let path = url.path();
                    if path.contains("/"){
                        return Err(format!("youtube share link contains '/' in the path {}", path ));
                    }
                    return Ok(format!("https://youtube.com/watch?v={}", path));
                } else{
                    return Err(format!("not a valid youtube host: {}", self.url));
                }
            }
            Err(e) => {return Err(e.to_string())}
        }
        Err("Invalid Youtube URL".to_string())
    }
}

#[derive(Debug, SpacetimeType, PartialEq, Eq, Clone)]
pub enum ReactionStatus{
    Open,
    Reacted(Option<YtLinks>),
    DMCABanned,
    WontReact
}

// ------------------- Tables  -------------------

#[derive(Debug, PartialEq, Eq, Clone)]
#[table(accessor = music, public)]
pub struct Music{
    #[primary_key]
    #[auto_inc]
    pub row_id: u32,
    #[unique]
    pub link: String,
    #[index(btree)]
    pub title: String,
    #[index(btree)]
    pub artist: String,
    #[index(btree)]
    pub album: Option<String>,
    pub status: ReactionStatus,
    pub request_count: u32,

}

#[table(accessor = unchecked_music, public)]
pub struct UncheckedMusic{
    #[primary_key]
    pub row_id: u32,
}

#[table(accessor = scheduled_link_checker, private, scheduled(scheduled_link_checker_reducer))]
pub struct ScheduledLinkChecker{
    #[primary_key]
    #[auto_inc]
    pub scheduled_id: u64,
    pub scheduled_at: ScheduleAt,

}


// ------------------- Internal Reducer -------------------
// Private by nature as it is scheduled.

#[procedure]
pub fn scheduled_link_checker_reducer(ctx:&mut ProcedureContext, _row:ScheduledLinkChecker)->Result<(),String>{
    // Getting all rows that need to be checked through the YouTube API
    let mut rows = ctx.with_tx(|tx|{
        let mut unchecked_rows : Vec<Music> = Vec::new();
        for unchecked_music in tx.db.unchecked_music().iter(){
            unchecked_rows.push(tx.db.music().row_id().find(unchecked_music.row_id).unwrap());
        }
        unchecked_rows
    });

    // getting the Video information outside a Transaction.
    for music_row in &mut rows{
        // Doing an HTTP call from inside the DB.
        // It is non-blocking to other Transactions/reducer calls but blocking to itself.
        // Getting the data from the YouTube API (IDK the right https code)
        let request = spacetimedb::http::Request::builder()
            .uri("https://example.invalid/upload")
            .method("POST")
            .header("Content-Type", "text/plain")
            .body("This is the body of the HTTP request")
            .expect("Building `Request` object failed");
        match ctx.http.send(request) {
            Ok(response) => {
                let (response, body) = response.into_parts();
                log::info!(
                "Got response with status {} and body {}",
                response.status,
                body.into_string_lossy(),
                );
                music_row.artist = "hi".to_string();
                // Updating the Music row with the data of the video.

            }
            Err(error) => log::error!("Request failed: {error:?}"),
        }
    }

    // Writing back the updated rows into the db as one Transaction
    ctx.with_tx(|tx|{
        for music_row in &rows{
            tx.db.music().row_id().update(music_row.clone());
            tx.db.unchecked_music().row_id().delete(music_row.row_id);
        }

    });
    Ok(())
}

// ------------------- Reducer -------------------
// Client API functions

#[reducer]
pub fn request_add_music(ctx:&ReducerContext, link: YtLinks) -> Result<(), String>{
    match link.validate_and_sanitize_url(){
        Ok(url) => {
            if let Some(mut music) = ctx.db.music().link().find(url){
                music.request_count+=1;
                ctx.db.music().row_id().update(music);
            } else {
                let row = ctx.db.music().insert(Music{
                    row_id: 0,
                    link: link.url,
                    title: "".to_string(),
                    artist: "".to_string(),
                    album: None,
                    status: ReactionStatus::Open,
                    request_count: 1,
                });
                ctx.db.unchecked_music().insert(UncheckedMusic{ row_id: row.row_id });
                if ctx.db.scheduled_link_checker().count() == 0{
                    ctx.db.scheduled_link_checker().insert(ScheduledLinkChecker{
                        scheduled_id: 0,
                        scheduled_at: (ctx.timestamp + Duration::from_millis(500)).into(), // Timestamp scheduled runs once
                    });
                }

            }
        }
        Err(e) => {return Err(e)}
    }
    Ok(())
}

#[reducer]
pub fn admin_direct_update_music(ctx:&ReducerContext, music: Music) -> Result<(), String>{
    // general function to change or insert a music row to for example change the ReactionStatus
    // making sure the user is an admin
    if ctx.db.admin_user().identity().find(ctx.sender()).is_none(){
        return Err(format!("Unauthorized try to call 'update_music' by {}", ctx.sender()))
    }
    ctx.db.music().row_id().insert_or_update(music);
    Ok(())
}

// ------------------- Views -------------------
// functions for row or column level security used on private tables.


