use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Penalty {
    #[default]
    None,
    PlusTwo,
    Dnf,
}

impl Penalty {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "",
            Self::PlusTwo => "+2",
            Self::Dnf => "DNF",
        }
    }
}

fn default_puzzle_key() -> String {
    "333".to_string()
}

fn default_session_id() -> String {
    "default".to_string()
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Solve {
    pub id: u64,
    pub time_ms: u64,
    pub scramble: String,
    #[serde(default = "default_puzzle_key")]
    pub puzzle_key: String,
    #[serde(default = "default_session_id")]
    pub session_id: String,
    pub penalty: Penalty,
    pub timestamp_ms: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Session {
    pub id: String,
    pub name: String,
    pub created_at_ms: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct BackupDocument {
    pub version: u8,
    pub solves: Vec<Solve>,
    pub sessions: Vec<Session>,
    pub active_session_id: String,
}

impl Solve {
    pub fn effective_time_ms(&self) -> Option<u64> {
        match self.penalty {
            Penalty::None => Some(self.time_ms),
            Penalty::PlusTwo => Some(self.time_ms.saturating_add(2_000)),
            Penalty::Dnf => None,
        }
    }
}
