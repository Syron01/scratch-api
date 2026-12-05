use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct LoginReq {
    pub username: String,
    pub password: String,
}

#[derive(Serialize)]
pub struct LoginRes {
    pub api_token: String,
    pub username: String,
    pub user_id: i64,
    pub scratch_token: String,
}

#[derive(Deserialize)]
pub struct CommentReq {
    pub content: String,
    #[serde(default)]
    pub parent_id: Option<i64>,
    #[serde(default)]
    pub commentee_id: Option<i64>,
}

#[derive(Deserialize)]
#[allow(dead_code)] // fields validated at boundary; consumed when WS cloud lands
pub struct CloudSetReq {
    pub project_id: i64,
    pub variable: String,
    pub value: String,
}

#[derive(Deserialize)]
pub struct ProjectUpdateReq {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub instructions: Option<String>,
    #[serde(default)]
    pub visibility: Option<String>,
    #[serde(default)]
    pub comments_allowed: Option<bool>,
}

#[derive(Deserialize)]
pub struct PageQuery {
    #[serde(default)]
    pub offset: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
    #[serde(default)]
    pub page: Option<i64>,
}

#[derive(Deserialize)]
pub struct TranslateQuery {
    pub text: String,
    pub to: String,
    #[serde(default)]
    pub from: Option<String>,
}

