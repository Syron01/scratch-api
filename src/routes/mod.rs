pub mod accounts;
pub mod assets;
pub mod auth;
pub mod batch;
pub mod cloud;
pub mod docs;
pub mod forums;
pub mod messages;
pub mod misc;
pub mod projects;
pub mod studios;
pub mod unofficial;
pub mod users;
pub mod util;

use axum::Router;
use std::sync::Arc;

use crate::state::AppState;

pub fn api_router() -> Router<Arc<AppState>> {
    Router::new()
        .merge(auth::router())
        .merge(users::router())
        .merge(projects::router())
        .merge(studios::router())
        .merge(cloud::router())
        .merge(forums::router())
        .merge(misc::router())
        .merge(messages::router())
        .merge(unofficial::router())
        .merge(assets::router())
        .merge(accounts::router())
        .merge(batch::router())
        .merge(batch::extra_routes())
}
